use super::*;
pub mod compact;
use crate::storage::compatibility::StorageInfo;
use crate::ui::labels;
use iced::widget::column;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    ClearPreviews,
    Optimize,
    Backup,
    Copy,
    Wizard(compact::Click),
    Zip(Uuid),
    Delete(Uuid),
    ClearAll,
    Confirm,
    Cancel,
}

impl Control {
    pub(super) fn action(self) -> Action {
        match self {
            Self::Confirm => Action::Confirm,
            Self::Cancel => Action::Cancel,
            other => Action::Request(other),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Open,
    Wizard(compact::Event),
    FinishWizardClose,
    Request(Control),
    Confirm,
    Cancel,
    Loaded(Result<Box<Refresh>, String>),
}

#[derive(Debug, Clone)]
pub struct Refresh {
    info: StorageInfo,
    warning: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    wizard: Option<compact::Wizard>,
    styles: compact::ReviewStyles,
    info: Option<StorageInfo>,
    confirmation: Option<Control>,
    warning: Option<String>,
    reload_previews: bool,
    running: Option<Control>,
}

impl State {
    pub(super) fn copying(&self) -> bool {
        self.wizard.is_some()
    }
    pub(super) fn confirming_deletion(&self) -> bool {
        matches!(
            self.confirmation,
            Some(Control::Delete(_) | Control::ClearAll)
        )
    }
}

impl Shell {
    pub(super) fn update_storage(&mut self, action: Action) -> Task<Message> {
        if self.nav.overlay != Some(Overlay::Settings) {
            return Task::none();
        }
        match action {
            Action::Open
                if self.nav.dialog.is_none() && !self.nav.saving && !self.cinema.saving =>
            {
                self.storage = State {
                    styles: std::mem::take(&mut self.storage.styles),
                    ..Default::default()
                };
                self.nav.dialog = Some(Dialog::Storage);
                self.storage_operation(None)
            }
            _ if self.nav.dialog != Some(Dialog::Storage) => Task::none(),
            Action::FinishWizardClose => self.finish_wizard_close(),
            Action::Wizard(compact::Event::Click(c)) | Action::Request(Control::Wizard(c))
                if c == compact::Click::Close
                    || c == compact::Click::Details && self.inspecting() =>
            {
                self.request_wizard_close()
            }
            Action::Wizard(e) => self.update_wizard(e),
            Action::Request(Control::Wizard(c)) => self.update_wizard(compact::Event::Click(c)),
            _ if self.storage.wizard.is_some() => Task::none(),
            Action::Request(control) if !self.nav.saving && self.storage.confirmation.is_none() => {
                let Some(info) = &self.storage.info else {
                    return Task::none();
                };
                match control {
                    Control::Backup => {
                        if self.catalog_scanning
                            || self.startup_optimization_running()
                            || self.cinema.saving
                        {
                            self.storage.warning =
                                Some("Дождитесь завершения проверки библиотеки".into());
                            return Task::none();
                        }
                        return self.storage_operation(Some(control));
                    }
                    Control::ClearPreviews if info.preview_bytes > 0 => {
                        return self.storage_operation(Some(control));
                    }
                    Control::Zip(id)
                        if info
                            .archives
                            .iter()
                            .any(|a| a.id == id && a.available && !a.zip) =>
                    {
                        return self.storage_operation(Some(control));
                    }
                    Control::Delete(id) if info.archives.iter().any(|a| a.id == id) => {}
                    Control::ClearAll if !info.archives.is_empty() => {}
                    Control::Copy => {
                        if self.startup_optimization_running() {
                            self.storage.warning =
                                Some("Дождитесь завершения фоновой проверки".into());
                            return Task::none();
                        }
                        return self.open_wizard();
                    }
                    Control::Optimize if !self.startup_optimization_running() => {
                        self.optimization = None;
                        return self.run_optimization();
                    }
                    _ => return Task::none(),
                }
                self.storage.confirmation = Some(control);
                self.focus = Some(Focus::StorageControl(Control::Cancel));
                Task::none()
            }
            Action::Confirm if !self.nav.saving => {
                let Some(control) = self.storage.confirmation.take() else {
                    return Task::none();
                };
                self.focus = Some(Focus::Close);
                self.storage_operation(Some(control))
            }
            Action::Cancel if !self.nav.saving => {
                self.focus = self.storage.confirmation.take().map(Focus::StorageControl);
                Task::none()
            }
            Action::Loaded(result) => {
                self.nav.saving = false;
                self.storage.running = None;
                let warning = match result {
                    Ok(refresh) => {
                        self.storage.info = Some(refresh.info);
                        refresh.warning
                    }
                    Err(error) => Some(error),
                };
                // A failed replacement can leave a valid ZIP behind. Keep
                // the original error visible after reloading the archive list.
                if let Some(error) = warning {
                    self.storage.warning = Some(match self.storage.warning.take() {
                        Some(previous) => format!("{previous}\n{error}"),
                        None => error,
                    });
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub(super) fn storage_operation(&mut self, control: Option<Control>) -> Task<Message> {
        if self.storage.copying() {
            return Task::none();
        }
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let library = session.library.clone();
        let archive_ids: Vec<_> = self
            .storage
            .info
            .iter()
            .flat_map(|info| &info.archives)
            .map(|a| a.id)
            .collect();
        self.nav.saving = true;
        self.storage.running = control;
        self.storage.warning = None;
        self.storage.reload_previews |=
            matches!(control, Some(Control::ClearPreviews | Control::Optimize));
        super::super::worker::run(
            move || {
                let library = library
                    .lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
                let result = match control {
                    None => library.prepare_archive_management(),
                    Some(Control::ClearPreviews) => library.clear_previews(),
                    Some(Control::Backup) => library.create_backup().map(|_| ()),
                    Some(Control::Optimize) => unreachable!("uses the optimization queue"),
                    Some(Control::Zip(id)) => library.compress_library_archive(id),
                    Some(Control::Delete(id)) => library.delete_library_archives(&[id]),
                    Some(Control::ClearAll) => library.delete_library_archives(&archive_ids),
                    Some(
                        Control::Confirm | Control::Cancel | Control::Copy | Control::Wizard(_),
                    ) => unreachable!(),
                };
                let warning = result.err().map(|error| error.to_string());
                let info = library.storage_info().map_err(|error| error.to_string())?;
                Ok(Box::new(Refresh { info, warning }))
            },
            |result| Message::Storage(Action::Loaded(result)),
        )
    }

    pub(super) fn dismiss_storage(&mut self) -> Task<Message> {
        if self.storage.wizard.is_some() {
            return self.request_wizard_close();
        }
        if self.nav.saving {
            return Task::none();
        }
        if self.storage.confirmation.is_some() {
            return self.update_storage(Action::Cancel);
        }
        self.nav.dialog = None;
        if std::mem::take(&mut self.storage.reload_previews) {
            self.load_covers()
        } else {
            Task::none()
        }
    }

    pub(super) fn storage_focus_targets(&self) -> Vec<Focus> {
        if let Some(w) = &self.storage.wizard {
            return w.targets();
        }
        if self.storage.confirmation.is_some() {
            return vec![
                Focus::StorageControl(Control::Cancel),
                Focus::StorageControl(Control::Confirm),
            ];
        }
        let mut targets = vec![Focus::Close];
        if let Some(info) = &self.storage.info {
            targets.push(Focus::StorageControl(Control::Optimize));
            targets.push(Focus::StorageControl(Control::Copy));
            if info.preview_bytes > 0 {
                targets.push(Focus::StorageControl(Control::ClearPreviews));
            }
            targets.push(Focus::StorageControl(Control::Backup));
            if !info.archives.is_empty() {
                targets.push(Focus::StorageControl(Control::ClearAll));
            }
            for archive in &info.archives {
                if archive.available && !archive.zip {
                    targets.push(Focus::StorageControl(Control::Zip(archive.id)));
                }
                targets.push(Focus::StorageControl(Control::Delete(archive.id)));
            }
        }
        targets
    }

    // The storage window keeps its widget tree, scroll position and depth
    // while the wizard enters or exits on a separate layer.
    pub(super) fn storage_wizard_layer(&self) -> Option<Element<'static, Message>> {
        let w = self.storage.wizard.as_ref()?;
        self.accessible.borrow_mut().clear();
        Some(self.wizard_view(w))
    }

    pub(super) fn storage_dialog(&self) -> Element<'_, Message> {
        let control = |label, target, primary| {
            self.action(
                label,
                Focus::StorageControl(target),
                Message::Storage(target.action()),
                primary,
            )
        };
        let muted = tokens::muted(self.light_theme);
        let bold = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        if let Some(action) = self.storage.confirmation {
            let (title, summary, confirm) = match action {
                Control::Delete(_) => (
                    labels::UDALIT_ARKHIV,
                    labels::VOSSTANOVIT_BIBLIOTEKU_IZ_ETOGO_ARKHIVA,
                    labels::UDALIT,
                ),
                Control::ClearAll => (
                    labels::UDALIT_VSE_ARKHIVY,
                    labels::ARKHIVY_OTKATA_BUDUT_UDALENY_BEZVOZVRATNO,
                    labels::UDALIT_VSE,
                ),
                _ => unreachable!(),
            };
            let tone = Tone::Danger;
            let body = column![
                self.confirm_heading(Icon::Discard, title, "", tone),
                self.confirm_warning(summary, tone)
            ];
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::StorageControl(Control::Cancel),
                    Message::Storage(Action::Cancel),
                    Tone::Neutral
                ),
                self.confirm_action(
                    confirm,
                    Focus::StorageControl(Control::Confirm),
                    Message::Storage(Action::Confirm),
                    tone
                ),
            ];
            return self.backdrop_with(self.confirm_panel(body, actions, 448.), Message::Dismiss);
        }

        let mut body = column![
            row![
                text(labels::KHRANILISHCHE).font(bold).size(20).width(Fill),
                self.action(labels::ZAKRYT, Focus::Close, Message::Dismiss, false),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(14);
        let opening = self.storage.info.is_none() && self.nav.saving;
        if !opening && self.nav.saving && !self.storage.copying() {
            let status = match self.storage.running {
                Some(Control::Optimize) => labels::SZHIMAEM_VLOZHENIYA_I_OBLOZHKI_ETO,
                Some(Control::Backup | Control::Zip(_)) => labels::SOZDAYOM_I_PROVERYAEM_ZIP_ARKHIV,
                _ => labels::PODOZHDITE,
            };
            body = body.push(text(status).size(13).color(muted));
        }
        if let Some(warning) = &self.storage.warning {
            body = body.push(text(warning).size(13));
        }

        let pending = StorageInfo {
            library_bytes: 0,
            cinema_bytes: 0,
            preview_bytes: 0,
            archives: Vec::new(),
        };
        let size = |bytes| {
            if opening {
                "…".to_owned()
            } else {
                size_text(bytes)
            }
        };
        if let Some(info) = self.storage.info.as_ref().or(opening.then_some(&pending)) {
            let working = row![
                column![
                    text(labels::RABOCHAYA_BIBLIOTEKA).size(14),
                    text(labels::format_label!(FORMAT_KINOTEKA [], size(info.cinema_bytes)))
                        .size(12)
                        .color(muted),
                ]
                .width(Fill)
                .spacing(2),
                text(size(info.library_bytes)).size(14),
                control(labels::OPTIMIZIROVAT, Control::Optimize, false),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center);
            let mut previews = row![
                column![
                    text(labels::PREV_YU).size(14),
                    text(labels::VOSSTANAVLIVAYUTSYA_IZ_ORIGINALOV)
                        .size(12)
                        .color(muted),
                ]
                .width(Fill)
                .spacing(2),
                text(size(info.preview_bytes)).size(14),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center);
            if opening || info.preview_bytes > 0 {
                previews = previews.push(control(
                    labels::OCHISTIT_PREV_YU,
                    Control::ClearPreviews,
                    false,
                ));
            }
            body = body.push(
                container(column![
                    container(working).padding([9, 12]),
                    iced::widget::rule::horizontal(1),
                    container(
                        row![
                            column![
                                text("Компактная копия").size(14),
                                text("Сохранить отдельно или заменить текущую библиотеку")
                                    .size(12)
                                    .color(muted)
                            ]
                            .spacing(2)
                            .width(Fill),
                            control("Настроить…", Control::Copy, false)
                        ]
                        .align_y(iced::Alignment::Center)
                    )
                    .padding([9, 12]),
                    iced::widget::rule::horizontal(1),
                    container(previews).padding([9, 12]),
                ])
                .width(Fill)
                .style(storage_panel),
            );
            let archive_bytes = info
                .archives
                .iter()
                .fold(0_u64, |sum, a| sum.saturating_add(a.bytes));
            let mut header = row![
                column![
                    text(labels::ARKHIVY).font(bold).size(16),
                    text(if opening {
                        "Подсчёт…".into()
                    } else {
                        format!(
                            "{} · {}",
                            archive_count(info.archives.len()),
                            size_text(archive_bytes)
                        )
                    })
                    .size(12)
                    .color(muted),
                ]
                .spacing(3)
                .width(Fill),
            ]
            .align_y(iced::Alignment::Center);
            header = header
                .spacing(8)
                .push(control("Создать бэкап", Control::Backup, false));
            if !info.archives.is_empty() {
                header = header.push(control(labels::OCHISTIT_VSE, Control::ClearAll, false));
            }
            body = body.push(header);
            if info.archives.is_empty() {
                body = body.push(
                    text(if opening {
                        "Проверяем наличие архивов…"
                    } else {
                        "Здесь появятся резервные копии библиотеки в формате ZIP."
                    })
                    .size(13)
                    .color(muted),
                );
            }
            for archive in &info.archives {
                let details = labels::format_label!(FORMAT_DREAMLIST_FORMAT [],
                    archive
                        .created_at
                        .with_timezone(&chrono::Local)
                        .format("%d.%m.%Y, %H:%M"),
                    archive.created_with,
                    archive.format.layout,
                    archive.format.cinema,
                );
                let mut item = row![
                    container(Icon::Archive.view().width(16).height(16))
                        .center(34)
                        .style(|theme| {
                            let mut style = tokens::chip_surface(theme);
                            style.border.radius = 8.into();
                            style
                        }),
                    column![
                        text(format!(
                            "DreamList-{}{}",
                            archive
                                .created_at
                                .with_timezone(&chrono::Local)
                                .format("%Y-%m-%d-%H%M%S"),
                            if archive.zip { ".zip" } else { "" }
                        ))
                        .font(bold)
                        .size(14),
                        text(details).size(11).color(muted),
                    ]
                    .spacing(4)
                    .width(Fill),
                    text(if archive.available {
                        size_text(archive.bytes)
                    } else {
                        labels::FAYL_NEDOSTUPEN.into()
                    })
                    .font(bold)
                    .size(14),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center);
                if archive.available && !archive.zip {
                    item = item.push(control(
                        labels::SZHAT_V_ZIP,
                        Control::Zip(archive.id),
                        false,
                    ));
                }
                item = item.push(control(
                    labels::UDALIT_ARKHIV_2,
                    Control::Delete(archive.id),
                    false,
                ));
                body = body.push(
                    container(item)
                        .padding([12, 12])
                        .width(Fill)
                        .style(storage_panel),
                );
            }
        }

        let panel = container(
            scrollable(container(body).padding(iced::Padding {
                right: 9.,
                ..iced::Padding::ZERO
            }))
            .height(iced::Length::Shrink),
        )
        .id("storage-panel")
        .width((self.size.width - 48.).clamp(270., 670.))
        .max_height(self.size.height - 48.)
        .padding(20)
        .style(storage_panel);
        self.backdrop_with(panel.into(), Message::Dismiss)
    }
}

fn storage_panel(theme: &iced::Theme) -> container::Style {
    let mut style = tokens::panel(theme);
    if theme.palette().background.r < 0.5 {
        style.background = Some(iced::Color::from_rgb8(16, 16, 18).into());
        style.border.color = iced::Color::from_rgb8(43, 43, 49);
    }
    style
}

pub(super) fn size_text(bytes: u64) -> String {
    if bytes < 1_000 {
        labels::format_label!(FORMAT_B[bytes])
    } else {
        let (divisor, unit) = if bytes >= 1_000_000_000 {
            (1_000_000_000., labels::GB)
        } else if bytes >= 1_000_000 {
            (1_000_000., labels::MB)
        } else {
            (1_000., labels::KB)
        };
        format!("{:.1} {unit}", bytes as f64 / divisor).replace('.', ",")
    }
}

fn archive_count(count: usize) -> String {
    let noun = match (count % 10, count % 100) {
        (_, 11..=14) => labels::ARKHIVOV,
        (1, _) => labels::ARKHIV,
        (2..=4, _) => labels::ARKHIVA,
        _ => labels::ARKHIVOV,
    };
    format!("{count} {noun}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "check stable storage panel dimensions on first load"]
    fn render_storage_opening() {
        use super::super::visual_tests::render;
        let mut shell = Shell::with_demo(true);
        shell.nav.overlay = Some(Overlay::Settings);
        shell.nav.dialog = Some(Dialog::Storage);
        shell.size = Shell::MIN_WINDOW_SIZE;
        shell.nav.saving = true;
        let opening = render(&shell, "storage-opening");
        shell.nav.saving = false;
        shell.storage.info = Some(StorageInfo {
            library_bytes: 150_000_000,
            preview_bytes: 4_000_000,
            cinema_bytes: 40_000_000,
            archives: vec![],
        });
        let ready = render(&shell, "storage-loaded");
        assert_eq!(opening.0["storage-panel"], ready.0["storage-panel"]);
        assert!(ready.0["storage-panel"].height < 420.);
        use crate::storage::compatibility::{ArchiveInfo, Format};
        shell
            .storage
            .info
            .as_mut()
            .unwrap()
            .archives
            .push(ArchiveInfo {
                id: Uuid::new_v4(),
                name: "backup.zip".into(),
                created_at: "2026-12-28T11:03:04Z".parse().unwrap(),
                created_with: env!("CARGO_PKG_VERSION").into(),
                format: Format {
                    layout: 2,
                    cinema: 2,
                },
                bytes: 107_500_000,
                zip: true,
                available: true,
            });
        assert!(
            shell
                .storage_focus_targets()
                .contains(&Focus::StorageControl(Control::Backup))
        );
        render(&shell, "storage-backup");
        shell.light_theme = true;
        render(&shell, "storage-backup-light");
    }

    #[test]
    fn optimize_now_enters_the_shared_preflight_without_an_extra_confirmation() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let info = session.library.lock().unwrap().storage_info().unwrap();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        shell.nav.overlay = Some(Overlay::Settings);
        shell.nav.dialog = Some(Dialog::Storage);
        shell.storage.info = Some(info);
        let _ = shell.update(Message::Storage(Action::Request(Control::Optimize)));
        assert!(shell.startup_optimization_running());
        assert!(shell.storage.confirmation.is_none());
    }

    #[test]
    #[ignore = "uses a disposable copy of a local library for measurements and screenshots"]
    fn render_and_measure_storage() {
        let Some(path) = std::env::var_os("DREAMLIST_STORAGE_COPY").map(std::path::PathBuf::from)
        else {
            return;
        };
        let settings = tempfile::tempdir().unwrap();
        let LibraryOpen::Ready(session) =
            Session::open_with_consent(settings.path(), &path, false, false, None).unwrap()
        else {
            panic!("storage fixture must be opened normally");
        };
        let before = session.library.lock().unwrap().storage_info().unwrap();
        let mut shell = Shell::with_demo(false);
        shell.size = Size::new(1100., 800.);
        shell.nav.overlay = Some(Overlay::Settings);
        shell.loader.state = LoadState::Ready(*session);
        super::super::visual_tests::render(&shell, "storage-native-settings");
        shell.nav.dialog = Some(Dialog::Storage);
        shell.storage.info = Some(before.clone());
        super::super::visual_tests::render(&shell, "storage-native-before");

        if std::env::var_os("DREAMLIST_STORAGE_SCREENSHOT_ONLY").is_some() {
            shell.storage.confirmation = Some(Control::ClearAll);
            super::super::visual_tests::render(&shell, "storage-native-confirm");
            return;
        }
        let LoadState::Ready(session) = &shell.loader.state else {
            unreachable!()
        };
        let library = session.library.lock().unwrap();
        for archive in &before.archives {
            if !archive.zip {
                library.compress_library_archive(archive.id).unwrap();
            }
        }
        library.optimize_media_storage().unwrap();
        // A library may already be optimized and start with an empty preview cache.
        library.clear_previews().unwrap();
        let cleared = library.storage_info().unwrap();
        assert_eq!(cleared.preview_bytes, 0);
        let manifests: Vec<_> = library
            .indexed_card_ids()
            .unwrap()
            .into_iter()
            .map(|id| library.read_card(id).unwrap().card().manifest.clone())
            .collect();
        drop(library);
        let has_media = manifests.iter().any(|card| !card.media.is_empty());
        for manifest in manifests {
            for item in &manifest.media {
                assert!(
                    super::super::super::media_state::stored_poster(
                        &session.path,
                        &session.library,
                        manifest.id,
                        item
                    )
                    .is_some()
                );
            }
        }
        let after = session.library.lock().unwrap().storage_info().unwrap();
        assert_eq!(after.preview_bytes > 0, has_media);
        assert_eq!(
            after.library_bytes,
            cleared.library_bytes + after.preview_bytes
        );
        println!("before {before:?}\ncleared {cleared:?}\nwith all previews {after:?}");
        shell.storage.info = Some(after);
        super::super::visual_tests::render(&shell, "storage-native-after");
        shell.storage.confirmation = Some(Control::ClearAll);
        super::super::visual_tests::render(&shell, "storage-native-confirm");
    }
}
