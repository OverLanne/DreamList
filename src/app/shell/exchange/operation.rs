use super::*;
use iced::widget::{column, progress_bar, tooltip};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Prompt {
    Close,
    Quit,
    Stop,
}

pub(super) struct Job {
    pub progress: Arc<files::Progress>,
    name: String,
    pub hidden: bool,
    collapsed: bool,
    prompt: Option<Prompt>,
    was_paused: bool,
    missing_links: usize,
    pub quit_after: bool,
}
impl Job {
    pub(super) fn filename(&self) -> &str {
        &self.name
    }
    fn ask(&mut self, prompt: Prompt) {
        if self.prompt.is_none() {
            self.was_paused = self.progress.snapshot().paused;
            self.progress.pause(true);
        }
        self.prompt = Some(prompt);
    }
    fn stay(&mut self) {
        self.prompt = None;
        self.progress.pause(self.was_paused);
        self.quit_after = false;
    }
    pub fn handle(&mut self, action: Action) {
        match action {
            Action::Quit => self.ask(Prompt::Quit),
            Action::Close if self.prompt.is_some() => self.stay(),
            Action::Close => self.ask(Prompt::Close),
            Action::Stop => {
                self.quit_after = self.prompt == Some(Prompt::Quit);
                if self.progress.snapshot().committing {
                    self.prompt = None;
                } else {
                    self.ask(Prompt::Stop);
                }
            }
            Action::Stay => self.stay(),
            Action::Resume if self.prompt == Some(Prompt::Stop) => {
                self.was_paused = false;
                self.stay();
            }
            Action::Background if self.prompt == Some(Prompt::Close) => {
                self.stay();
                self.hidden = true;
            }
            Action::ConfirmStop(keep) if self.prompt == Some(Prompt::Stop) => {
                self.progress.stop(keep);
                self.prompt = None;
            }
            Action::Pause if self.prompt.is_none() => {
                self.progress.pause(!self.progress.snapshot().paused);
            }
            Action::Collapse if self.prompt.is_none() => {
                self.collapsed = !self.collapsed;
                if self.collapsed {
                    self.hidden = true;
                }
            }
            _ => {}
        }
    }
}
pub(in crate::app::shell) fn pulses() -> impl iced::futures::Stream<Item = Message> {
    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if tx.unbounded_send(msg(Action::Pulse)).is_err() {
                break;
            }
        }
    });
    rx
}
impl Shell {
    pub(in crate::app::shell) fn exchange_icon(
        &self,
        id: &str,
        icon: Icon,
        label: &str,
        action: Action,
        enabled: bool,
    ) -> Element<'static, Message> {
        let message = msg(action);
        let button = button(container(icon.view().width(16).height(16)).center(32))
            .padding(0)
            .style(|t, s| tokens::control(t, s, false, false))
            .on_press_maybe(enabled.then_some(message.clone()));
        tooltip(
            self.accessible_control(id.into(), label, enabled, message, button),
            text(label.to_owned()).size(12),
            tooltip::Position::Top,
        )
        .into()
    }
}
impl State {
    pub(in crate::app::shell) fn needs_tick(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|j| !j.progress.snapshot().paused)
    }
    pub(super) fn job_action(&mut self, action: Action) {
        let job = self.job.as_mut().expect("active transfer");
        let stop = matches!(action, Action::Stop);
        job.handle(action);
        if stop
            && job.prompt == Some(Prompt::Stop)
            && self.importing
            && self.section == Section::Notes
        {
            let done = job.progress.snapshot().done;
            let rows = self
                .selected
                .iter()
                .copied()
                .filter(|i| self.keep(*i))
                .take(done)
                .map(|i| &self.input[i])
                .collect::<Vec<_>>();
            let ids = rows
                .iter()
                .filter_map(|r| r.get("ID").parse::<u64>().ok())
                .collect::<HashSet<_>>();
            let missing = rows
                .iter()
                .filter_map(|r| r.note_links().ok())
                .flatten()
                .filter(|id| !ids.contains(id))
                .count();
            self.job.as_mut().unwrap().missing_links = missing;
        }
    }
    pub(in crate::app::shell) fn running(&self) -> bool {
        self.job.is_some()
    }
    pub(in crate::app::shell) fn visible(&self) -> bool {
        self.job.as_ref().is_none_or(|j| !j.hidden)
    }
    pub(in crate::app::shell) fn confirming(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.prompt.is_some())
    }
    pub(in crate::app::shell) fn begin_job(&mut self, path: PathBuf) -> Arc<files::Progress> {
        let progress = Arc::new(files::Progress::default());
        self.job = Some(Job {
            progress: progress.clone(),
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            hidden: false,
            collapsed: false,
            prompt: None,
            was_paused: false,
            missing_links: 0,
            quit_after: false,
        });
        progress
    }
    pub(in crate::app::shell) fn toast(&self, shell: &Shell) -> Option<Element<'_, Message>> {
        let job = self.job.as_ref()?;
        let p = job.progress.snapshot();
        let fraction = if p.total_bytes > 0 {
            p.bytes as f32 / p.total_bytes as f32
        } else if p.total > 0 {
            p.done as f32 / p.total as f32
        } else {
            0.
        };
        let percent = (fraction * 100.).min(99.).floor();
        if job.collapsed {
            let ring =
                super::super::optimization::progress_ring(percent, shell.light_theme, p.paused);
            let open = button(ring)
                .padding(2)
                .style(|t, _| button::Style {
                    background: Some(tokens::surface(t).into()),
                    border: iced::Border::default().rounded(32),
                    ..Default::default()
                })
                .on_press(msg(Action::Collapse));
            return Some(
                tooltip(
                    shell.accessible_control(
                        "transfer-expand".into(),
                        "Развернуть прогресс",
                        true,
                        msg(Action::Collapse),
                        open,
                    ),
                    text(format!("{} · {percent}%", job.name)).size(12),
                    tooltip::Position::Left,
                )
                .into(),
            );
        }
        let title = if self.importing {
            "Импорт"
        } else if self.backup {
            "Архив библиотеки"
        } else {
            "Экспорт"
        };
        let stage = if p.paused {
            "На паузе"
        } else if p.stage.is_empty() {
            "Подготовка…"
        } else {
            p.stage
        };
        let counts = if p.total_bytes > 0 {
            format!(
                "{:.1} / {:.1} МБ",
                p.bytes as f64 / 1048576.,
                p.total_bytes as f64 / 1048576.
            )
        } else if p.total > 0 {
            format!("{} из {}", p.done, p.total)
        } else {
            String::new()
        };
        let known = p.total_bytes > 0 || p.total > 0;
        let pct = if known {
            format!("{percent}%")
        } else {
            "…".into()
        };
        let color = if p.paused {
            if shell.light_theme {
                iced::Color::from_rgb8(144, 94, 36)
            } else {
                iced::Color::from_rgb8(232, 184, 125)
            }
        } else {
            tokens::accent(shell.light_theme)
        };
        let muted = tokens::muted(shell.light_theme);
        let bold = iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        };
        let enabled = !p.committing && !p.cancelled;
        let controls = row![
            shell.exchange_icon(
                "transfer-pause",
                if p.paused { Icon::Play } else { Icon::Pause },
                if p.paused {
                    "Продолжить"
                } else {
                    "Приостановить"
                },
                Action::Pause,
                enabled
            ),
            shell.exchange_icon(
                "transfer-stop",
                Icon::Stop,
                "Прервать…",
                Action::Stop,
                enabled
            ),
            shell.exchange_icon(
                "transfer-collapse",
                Icon::ChevronDown,
                "Свернуть в кружок",
                Action::Collapse,
                true
            )
        ]
        .spacing(1);
        let bar = progress_bar(0.0..=100., percent).girth(4).style(move |t| {
            let mut style = progress_bar::primary(t);
            style.bar = color.into();
            style
        });
        let file = || {
            text(&job.name)
                .size(15)
                .font(bold)
                .wrapping(iced::widget::text::Wrapping::None)
        };
        let layout = transfer_layout();
        let state = text(stage).size(12).color(color);
        let amount = text(counts).size(12).color(muted);
        let info: Element<'_, Message> = match layout {
            2 => {
                let ring =
                    super::super::optimization::progress_ring(percent, shell.light_theme, false);
                row![
                    ring,
                    column![file(), state, amount].spacing(1).width(Fill),
                    controls
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center)
                .into()
            }
            3 => column![
                row![
                    text(if p.paused { "Пауза" } else { title })
                        .size(12)
                        .color(color)
                        .width(Fill),
                    controls
                ]
                .align_y(iced::Alignment::Center),
                row![
                    text(pct).size(30).font(bold).color(color),
                    column![file(), amount].spacing(2).width(Fill)
                ]
                .align_y(iced::Alignment::Center)
                .spacing(12),
                bar
            ]
            .spacing(5)
            .into(),
            _ => column![
                row![column![file(), state].spacing(2).width(Fill), controls]
                    .align_y(iced::Alignment::Center),
                bar,
                row![amount.width(Fill), text(pct).size(12).font(bold)]
            ]
            .spacing(6)
            .into(),
        };
        Some(
            container(info)
                .width(match layout {
                    2 => 416.,
                    3 => 280.,
                    _ => 310.,
                })
                .padding([9, 12])
                .style(tokens::panel)
                .into(),
        )
    }
    pub(in crate::app::shell) fn confirmation(
        &self,
        shell: &Shell,
    ) -> Option<Element<'_, Message>> {
        let job = self.job.as_ref()?;
        let prompt = job.prompt?;
        let p = job.progress.snapshot();
        let title = match prompt {
            Prompt::Close => "Закрыть окно обмена?",
            Prompt::Quit => "Выйти из DreamList?",
            Prompt::Stop if self.importing => "Прервать импорт?",
            Prompt::Stop => "Прервать экспорт?",
        };
        shell.accessible.borrow_mut().clear();
        let mut body =
            column![shell.confirm_heading(Icon::Warning, title, job.name.clone(), Tone::Warning)]
                .spacing(12);
        let mut buttons = row![];
        let action =
            |label: &str, focus, act, tone| shell.confirm_action(label, focus, msg(act), tone);
        match prompt {
            Prompt::Close => {
                body = body.push(shell.confirm_detail(
                    "Операция может продолжиться в фоне. Её прогресс останется в углу окна.",
                ));
                buttons = buttons.push(action(
                    "Остаться",
                    Focus::Close,
                    Action::Stay,
                    Tone::Neutral,
                ));
                if !p.committing {
                    buttons = buttons.push(action(
                        "Прервать…",
                        Focus::Discard,
                        Action::Stop,
                        Tone::Warning,
                    ));
                }
                buttons = buttons.push(action(
                    "В фон",
                    Focus::Save,
                    Action::Background,
                    Tone::Primary,
                ));
            }
            Prompt::Quit => {
                body=body.push(shell.confirm_detail(if p.committing {"Идёт сохранение. Можно выйти после завершения записи."} else {"Операция ещё не завершена. Можно остаться в DreamList или выбрать, как завершить обмен перед выходом."}));
                buttons = buttons
                    .push(action(
                        "Остаться",
                        Focus::Close,
                        Action::Stay,
                        Tone::Primary,
                    ))
                    .push(action(
                        if p.committing {
                            "Выйти после записи"
                        } else {
                            "Остановить и выйти…"
                        },
                        Focus::Discard,
                        Action::Stop,
                        Tone::Warning,
                    ));
            }
            Prompt::Stop => {
                buttons = buttons.push(action(
                    "Продолжить",
                    Focus::Close,
                    Action::Resume,
                    Tone::Neutral,
                ));
                if self.importing {
                    body=body.push(shell.confirm_detail(format!("Подготовлено {} из {} записей. В библиотеку можно добавить только полностью подготовленные записи.",p.done,p.total)));
                    if job.missing_links > 0 {
                        body = body.push(shell.confirm_warning(
                            format!(
                                "Связей с пропущенными заметками: {}. Они будут исключены.",
                                job.missing_links
                            ),
                            Tone::Warning,
                        ));
                    }
                    buttons = buttons.push(action(
                        "Не сохранять",
                        Focus::Discard,
                        Action::ConfirmStop(false),
                        Tone::Danger,
                    ));
                    if p.done > 0 {
                        buttons = buttons.push(action(
                            &format!("Сохранить {}", p.done),
                            Focus::Save,
                            Action::ConfirmStop(true),
                            Tone::Primary,
                        ));
                    }
                } else {
                    body=body.push(shell.confirm_detail("Временный файл будет удалён. Существующий файл в выбранной папке сохранится."));
                    buttons = buttons.push(action(
                        "Прервать экспорт",
                        Focus::Discard,
                        Action::ConfirmStop(false),
                        Tone::Danger,
                    ));
                }
            }
        }
        Some(shell.confirm_panel(body, buttons, 520.))
    }
}
