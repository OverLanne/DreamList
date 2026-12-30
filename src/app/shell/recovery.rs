//! Recovery replaces the library surface; it is deliberately not a navigation Page.
use super::*;
use iced::{
    Alignment::Center,
    widget::{column, tooltip},
};
mod art;

pub(super) fn cosmos(light: bool, animate: bool) -> Element<'static, Message> {
    art::cosmos(light, animate)
}

#[derive(Default)]
pub(super) struct State {
    pub path: Option<std::path::PathBuf>,
    pub retrying: bool,
    #[cfg(test)]
    pub style: Option<Style>,
}

// Keep alternate compositions available for reuse without a route or a preference.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub(super) enum Style {
    Orbit,
    Aurora,
    Map,
    Lighthouse,
    Archive,
}

pub(super) fn blocked(message: &Message) -> bool {
    match message {
        Message::Animate(action, _) => blocked(action),
        Message::Navigate(Intent::Page(_) | Intent::Open(Overlay::Card(_) | Overlay::NewCard))
        | Message::Cinema(_)
        | Message::Related(_)
        | Message::TagFilter(_)
        | Message::LinkBack
        | Message::Tab(_)
        | Message::NoteSection(_)
        | Message::Storage(storage_manager::Action::Open)
        | Message::ManageCatalog(_)
        | Message::TrashOpen
        | Message::IndexRebuild
        | Message::Finder => true,
        _ => false,
    }
}

impl Shell {
    pub(super) fn recovering(&self) -> bool {
        self.recovery.retrying || matches!(self.loader.state, LoadState::Failed(_))
    }

    pub(super) fn enter_recovery(&mut self) {
        self.nav = Navigation::default();
        self.pending_motion = None;
        self.settings_capture += 1;
        self.settings_backdrop = None;
        self.focus = None;
        self.return_focus = None;
        self.recovery.retrying = false;
    }

    pub(super) fn leave_recovery(&mut self) {
        self.enter_recovery();
        self.recovery = State::default();
    }

    pub(super) fn recovery_targets(&self) -> Vec<Focus> {
        if self.recovery.retrying || self.nav.saving {
            return vec![];
        }
        vec![
            Focus::Settings,
            Focus::OpenLibrary,
            Focus::CreateLibrary,
            Focus::RetryLibrary,
        ]
    }

    fn recovery_action(
        &self,
        focus: Focus,
        label: &'static str,
        icon: Icon,
        action: Message,
        primary: bool,
    ) -> Element<'static, Message> {
        let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
        let enabled = !self.nav.saving && !self.recovery.retrying;
        let content = row![
            icon.view()
                .width(17)
                .height(17)
                .style(move |theme: &iced::Theme, _| iced::widget::svg::Style {
                    color: Some(if primary {
                        tokens::on_action(theme)
                    } else {
                        theme.palette().text
                    })
                }),
            text(label).size(14)
        ]
        .spacing(8)
        .align_y(Center);
        self.accessible_control(
            format!("recovery-{focus:?}"),
            label,
            enabled,
            action.clone(),
            button(content)
                .padding([11, 16])
                .on_press_maybe(enabled.then_some(action))
                .style(move |theme, status| {
                    let mut s = tokens::neutral_control(theme, status, focused);
                    if primary {
                        s.background = Some(tokens::action_fill(theme, status).into());
                        s.text_color = tokens::on_action(theme);
                        if focused {
                            s.border.color = theme.palette().text;
                        }
                    }
                    s
                }),
        )
    }

    pub(super) fn recovery_view(&self) -> Element<'static, Message> {
        let style = Style::Orbit;
        #[cfg(test)]
        let style = self.recovery.style.unwrap_or(style);
        let light = self.light_theme;
        let animate = self.motion_enabled()
            && self.nav.overlay.is_none()
            && self.nav.dialog.is_none()
            && self.migration.is_none()
            && self.compatibility_restore.is_none();
        let bold = |label: &'static str, size: u32| {
            text(label).size(size).font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..crate::ui::fonts::FAMILY
            })
        };
        let header = self.app_header(None);
        let muted = tokens::muted(light);
        let path = self.recovery.path.as_ref().map(|p| p.display().to_string());
        let reason = match &self.loader.state {
            LoadState::Failed(e) => e.as_str(),
            _ => "",
        };
        let hint = if self.recovery.retrying || self.nav.saving {
            "Проверяем доступ к библиотеке…"
        } else if reason.contains("os error 2)") {
            "Папка не найдена. Подключите диск или выберите другое расположение."
        } else if reason.contains("os error 13") || reason.contains("os error 1)") {
            "Проверьте права доступа к папке или выберите другую библиотеку."
        } else if reason.chars().any(|c| ('А'..='я').contains(&c))
            && reason.chars().count() <= 92
            && !reason.contains('/')
        {
            reason
        } else {
            "Проверьте доступ к папке или выберите другую библиотеку."
        };
        let emblem = art::emblem(style, light, animate);
        let heading = bold("Библиотека недоступна", 28);
        let subtitle = text(hint.to_owned()).size(14).color(muted);
        let path = path.unwrap_or_else(|| labels::PAPKA_NASTROEK_NEDOSTUPNA.into());
        let detail = if reason.is_empty() {
            path.clone()
        } else {
            format!("{path}\n{reason}")
        };
        let path = tooltip(
            row![
                Icon::Folder.view().width(16).height(16).style(move |_, _| {
                    iced::widget::svg::Style {
                        color: Some(tokens::accent(light)),
                    }
                }),
                text(path)
                    .size(13)
                    .color(muted)
                    .wrapping(text::Wrapping::Glyph)
                    .height(20)
            ]
            .spacing(8)
            .align_y(Center),
            container(text(detail).size(13).wrapping(text::Wrapping::Glyph))
                .max_width(590)
                .padding(12)
                .style(tokens::panel),
            tooltip::Position::Top,
        );
        let open = self.recovery_action(
            Focus::OpenLibrary,
            "Открыть библиотеку",
            Icon::FolderOpen,
            Message::ChooseLibrary(false),
            true,
        );
        let create = self.recovery_action(
            Focus::CreateLibrary,
            "Создать новую",
            Icon::FolderPlus,
            Message::ChooseLibrary(true),
            false,
        );
        let retry = self.recovery_action(
            Focus::RetryLibrary,
            "Проверить снова",
            Icon::Reset,
            Message::RetryLibrary,
            false,
        );
        let content: Element<'_, Message> = match style {
            Style::Orbit => column![
                emblem,
                heading,
                subtitle.center(),
                path,
                row![open, create].spacing(10),
                retry
            ]
            .align_x(Center)
            .spacing(16)
            .into(),
            Style::Aurora => row![
                column![emblem, heading, subtitle].width(368).spacing(12),
                container(
                    column![bold("Последняя папка", 18), path, open, create, retry].spacing(13)
                )
                .width(340)
                .padding(26)
                .style(tokens::panel)
            ]
            .align_y(Center)
            .spacing(56)
            .into(),
            Style::Map => container(
                column![
                    emblem,
                    heading,
                    row![path, retry].align_y(Center).spacing(12),
                    subtitle.center(),
                    row![
                        column![open, text("Указать путь к записям").size(12).color(muted)]
                            .spacing(7)
                            .align_x(Center),
                        column![create, text("Выбрать пустую папку").size(12).color(muted)]
                            .spacing(7)
                            .align_x(Center)
                    ]
                    .spacing(22)
                ]
                .align_x(Center)
                .spacing(18),
            )
            .width(600)
            .padding(28)
            .style(tokens::panel)
            .into(),
            Style::Lighthouse => container(
                column![
                    emblem,
                    heading,
                    subtitle,
                    path,
                    row![open, create].spacing(10),
                    retry
                ]
                .width(415)
                .spacing(15),
            )
            .padding(iced::Padding::ZERO.left(self.size.width * 0.07))
            .align_left(Fill)
            .into(),
            Style::Archive => container(
                column![
                    emblem,
                    heading,
                    subtitle,
                    container(row![path, retry].spacing(12).align_y(Center))
                        .padding(10)
                        .style(tokens::chip_surface),
                    row![open, create].spacing(10)
                ]
                .spacing(16),
            )
            .width(560)
            .padding(28)
            .style(tokens::panel)
            .into(),
        };
        column![
            header,
            stack![
                art::background(style, light, animate),
                container(content).center(Fill).padding(22)
            ]
        ]
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::settings::Settings;
    fn failed() -> Shell {
        let mut shell = Shell::with_demo(false);
        let token = shell.loader.begin();
        let _ = shell.update(Message::BootLibrary(
            token,
            Err("No such file or directory (os error 2)".into()),
            Settings {
                library_path: Some("/Volumes/Media/DreamList".into()),
                reduce_motion: true,
            },
        ));
        shell
    }

    #[test]
    fn picker_cancellation_reuses_header_image_and_keeps_failed_path() {
        let mut shell = failed();
        let path = shell.recovery.path.clone();
        let id = Shell::header_icon().id();
        for create in [true, false] {
            let _ = shell.update(Message::ChooseLibrary(create));
            let _ = shell.update(Message::WindowFocus(false));
            let _ = shell.update(Message::Directory(None));
            let _ = shell.update(Message::WindowFocus(true));
            assert_eq!(Shell::header_icon().id(), id);
            assert!(shell.recovering());
            assert_eq!(shell.recovery.path, path);
            assert!(!shell.nav.saving);
        }
    }

    #[test]
    fn boot_keeps_library_and_motion_settings_serialized() {
        let mut shell = Shell::with_demo(false);
        shell.loader.begin();
        shell.nav.overlay = Some(Overlay::Settings);
        let previous = shell.reduce;
        for command in [Message::ChooseLibrary(true), Message::Reduce, Message::Save] {
            assert_eq!(shell.update(command).units(), 0);
        }
        assert_eq!(shell.reduce, previous);
        assert!(!shell.nav.saving);
        assert!(!shell.targets().contains(&Focus::OpenLibrary));
    }

    #[test]
    fn recovery_blocks_navigation_and_survives_settings() {
        let mut shell = failed();
        assert!(shell.recovering() && shell.reduce);
        for action in [
            Message::Navigate(Intent::Page(Page::Cinema)),
            Message::Navigate(Intent::Page(Page::List)),
            Message::Navigate(Intent::Open(Overlay::NewCard)),
            Message::Dismiss,
            Message::Animate(Box::new(Message::Navigate(Intent::Page(Page::List))), false),
        ] {
            let _ = shell.update(action);
            assert!(shell.recovering() && shell.pending_motion.is_none());
            assert_eq!(shell.nav.page, Page::Home);
            assert_eq!(shell.nav.overlay, None);
        }
        assert!(!shell.targets().contains(&Focus::Home));
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Settings)));
        let _ = shell.update(Message::SettingsFrame(shell.settings_capture, None));
        assert_eq!(shell.nav.overlay, Some(Overlay::Settings));
        assert!(!shell.targets().contains(&Focus::StorageOpen));
        let _ = shell.update(Message::Dismiss);
        assert!(shell.recovering());
        assert_eq!(shell.nav.overlay, None);
    }

    #[test]
    fn recovery_accepts_only_current_library_and_keeps_working_session_on_bad_switch() {
        let mut shell = failed();
        let stale = shell.loader.switch_library();
        shell.recovery.retrying = true;
        let current = shell.loader.switch_library();
        let _ = shell.update(Message::BootLibrary(
            stale,
            Err("old".into()),
            Settings::default(),
        ));
        assert!(shell.recovering() && shell.recovery.retrying);
        assert!(shell.recovery.path.is_some());
        let _ = shell.update(Message::BootLibrary(
            current,
            Err("missing".into()),
            Settings::default(),
        ));
        assert!(shell.recovering() && !shell.recovery.retrying);
        let dir = tempfile::tempdir().unwrap();
        let session = Session::connect(
            &dir.path().join("settings"),
            &dir.path().join("lib"),
            true,
            false,
        )
        .unwrap();
        let _ = shell.update(Message::Connected(Ok(session)));
        assert!(!shell.recovering());
        assert_eq!(shell.nav.page, Page::Home);
        assert!(shell.targets().contains(&Focus::List));
        let _ = shell.update(Message::Connected(Err("other".into())));
        assert!(!shell.recovering());
        assert!(matches!(shell.loader.state, LoadState::Ready(_)));
    }

    #[test]
    #[ignore = "inspect all five recovery compositions and their light surfaces"]
    fn render_recovery() {
        let mut shell = failed();
        shell.size = Size::new(900., 640.);
        for style in [
            Style::Orbit,
            Style::Aurora,
            Style::Map,
            Style::Lighthouse,
            Style::Archive,
        ] {
            shell.recovery.style = Some(style);
            for light in [false, true] {
                shell.light_theme = light;
                super::super::visual_tests::render(&shell, &format!("recovery-{style:?}-{light}"));
                assert!(
                    shell
                        .accessible
                        .borrow()
                        .values()
                        .any(|e| e.control.id == "recovery-OpenLibrary")
                );
            }
        }
    }
}
