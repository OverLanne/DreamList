use super::*;
use iced::{
    Border, Color, Font,
    widget::{Space, column, tooltip},
};

fn icon(glyph: Icon, size: u32, color: Color) -> Element<'static, Message> {
    glyph
        .view()
        .width(size)
        .height(size)
        .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
        .into()
}

fn heading(value: &'static str, size: u32) -> iced::widget::Text<'static> {
    text(value).size(size).font(Font {
        weight: iced::font::Weight::Semibold,
        ..crate::ui::fonts::FAMILY
    })
}

fn frame(bg: Color, line: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        border: Border {
            width: 1.,
            color: line,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

impl Shell {
    pub(super) fn library_upgrade(&self, path: &std::path::Path) -> Element<'static, Message> {
        use labels::*;
        let color = |light, dark| {
            let (r, g, b) = if self.light_theme { light } else { dark };
            Color::from_rgb8(r, g, b)
        };
        let background = color((255, 255, 255), (16, 16, 18));
        let ink = color((22, 24, 30), (245, 245, 246));
        let secondary = color((86, 92, 104), (173, 174, 185));
        let line = color((222, 223, 229), (48, 48, 55));
        let light = self.light_theme;
        let mint = if light {
            tokens::accent(true)
        } else {
            Color::from_rgb8(54, 214, 163)
        };
        let foreground = if light {
            tokens::ON_GREEN
        } else {
            Color::from_rgb8(7, 24, 18)
        };
        let amber = color((134, 81, 16), (242, 191, 117));
        let enabled = !self.nav.saving && !self.cinema.saving;
        let full = path.display().to_string();
        let short = match (path.parent().and_then(|p| p.file_name()), path.file_name()) {
            (Some(parent), Some(folder)) => format!(
                "{} / {}",
                parent.to_string_lossy(),
                folder.to_string_lossy()
            ),
            _ => full.clone(),
        };
        let caption = tooltip(
            row![
                icon(Icon::Folder, 15, secondary),
                text(short)
                    .size(12)
                    .color(secondary)
                    .wrapping(text::Wrapping::Glyph)
                    .width(Fill)
                    .line_height(iced::Pixels(17.))
                    .height(17)
            ]
            .align_y(iced::Alignment::Center)
            .spacing(6),
            container(text(full).size(12).wrapping(text::Wrapping::Glyph))
                .max_width(470)
                .padding(8)
                .style(tokens::panel),
            tooltip::Position::Bottom,
        );
        let pair = |title, subtitle| {
            column![
                heading(title, 14).line_height(iced::Pixels(20.)),
                text(subtitle)
                    .size(12)
                    .color(secondary)
                    .line_height(iced::Pixels(17.))
            ]
            .spacing(3)
            .width(Fill)
        };
        let step = |glyph, title, subtitle| {
            row![
                container(icon(glyph, 18, mint))
                    .center(36)
                    .style(move |_| frame(mint.scale_alpha(0.1), Color::TRANSPARENT, 18.)),
                pair(title, subtitle)
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center)
        };
        let mut body = column![
            heading(PERENESTI_BIBLIOTEKU_V_NOVYY_FORMAT, 21).line_height(iced::Pixels(26.)),
            container(caption).padding(iced::Padding::new(0.).top(6))
        ]
        .spacing(16)
        .padding(22);
        body = match self.upgrade_choice {
            UpgradeChoice::Here => body.push(
                container(column![
                    step(Icon::Archive, MIGRATION_ARCHIVE, MIGRATION_BEFORE),
                    container(
                        container(Space::new())
                            .width(1)
                            .height(18)
                            .style(move |_| frame(line, line, 0.))
                    )
                    .center_x(36),
                    step(Icon::FolderInput, MIGRATION_MOVE, MIGRATION_DESTINATION)
                ])
                .padding([4, 0])
                .id("upgrade-steps"),
            ),
            choice => body.push(
                text(if choice == UpgradeChoice::Copy {
                    MIGRATION_NEW_DETAIL
                } else {
                    MIGRATION_OTHER_DETAIL
                })
                .size(13)
                .color(secondary)
                .line_height(iced::Pixels(19.)),
            ),
        };
        let mut options = column![].spacing(6);
        for (choice, glyph, title, subtitle) in [
            (
                UpgradeChoice::Here,
                Icon::FolderSync,
                PERENESTI_BIBLIOTEKU,
                MIGRATION_CURRENT,
            ),
            (
                UpgradeChoice::Copy,
                Icon::FolderPlus,
                SOZDAT_NOVUYU_PAPKU,
                MIGRATION_EMPTY,
            ),
            (
                UpgradeChoice::Other,
                Icon::FolderOpen,
                OTKRYT_DRUGUYU_BIBLIOTEKU,
                MIGRATION_EXISTING,
            ),
        ] {
            let selected = choice == self.upgrade_choice;
            let focus = Focus::UpgradeOption(choice);
            let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
            let radio = container(Space::new())
                .center(15)
                .style(move |_| container::Style {
                    border: Border {
                        width: if selected { 4. } else { 1. },
                        color: if selected { mint } else { secondary },
                        radius: 8.into(),
                    },
                    ..Default::default()
                });
            let message = Message::SelectUpgrade(choice);
            let control = button(
                row![
                    icon(glyph, 19, if selected { mint } else { ink }),
                    pair(title, subtitle),
                    radio
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center),
            )
            .width(Fill)
            .padding([11, 13])
            .on_press_maybe(enabled.then_some(message.clone()))
            .style(move |_, status| {
                let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        if selected {
                            mint.scale_alpha(0.10)
                        } else if hover {
                            ink.scale_alpha(0.06)
                        } else {
                            Color::TRANSPARENT
                        }
                        .into(),
                    ),
                    text_color: ink,
                    border: Border {
                        width: if focused { 2. } else { 1. },
                        color: if selected || focused { mint } else { line },
                        radius: 9.into(),
                    },
                    ..Default::default()
                }
            });
            let label = format!("{title}. {subtitle}");
            let accessible = if selected {
                labels::format_label!(FORMAT_VYBRANO[label])
            } else {
                label
            };
            options = options.push(self.accessible_control(
                format!("{focus:?}"),
                &accessible,
                enabled,
                message,
                control,
            ));
        }
        body = body.push(container(options).id("upgrade-options"));
        if self.upgrade_choice == UpgradeChoice::Here {
            body = body.push(
                container(
                    row![
                        icon(Icon::Warning, 19, amber),
                        text(POSLE_PERENOSA_DLYA_OTKRYTIYA_BIBLIOTEKI)
                            .size(13)
                            .width(Fill)
                            .line_height(iced::Pixels(19.))
                    ]
                    .spacing(10)
                    .align_y(iced::Alignment::Center),
                )
                .id("upgrade-warning")
                .padding([11, 13])
                .style(move |_| frame(amber.scale_alpha(0.08), Color::TRANSPARENT, 9.)),
            );
        }
        let label = if enabled { PRODOLZHIT } else { PODOZHDITE };
        let focused = self.keyboard_focus && self.focus == Some(Focus::ConfirmSave);
        let proceed = button(
            row![
                heading(label, 14).line_height(iced::Pixels(20.)),
                icon(Icon::Next, 16, foreground)
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        )
        .padding([10, 17])
        .on_press_maybe(enabled.then_some(Message::ContinueUpgrade))
        .style(move |theme, status| button::Style {
            background: Some(
                (if light {
                    tokens::action_fill(theme, status)
                } else {
                    mint
                })
                .scale_alpha(match status {
                    _ if !enabled => 0.55,
                    button::Status::Hovered | button::Status::Pressed => 0.94,
                    _ => 1.,
                })
                .into(),
            ),
            text_color: foreground,
            border: Border {
                width: if focused { 2. } else { 0. },
                color: ink,
                radius: 9.into(),
            },
            ..Default::default()
        });
        let action = self.accessible_control(
            format!("{:?}:{label}", Focus::ConfirmSave),
            label,
            enabled,
            Message::ContinueUpgrade,
            proceed,
        );
        let footer = container(action)
            .id("upgrade-footer")
            .align_right(Fill)
            .padding([14, 22]);
        container(column![
            scrollable(body).height(iced::Length::Shrink),
            container(Space::new())
                .width(Fill)
                .height(1)
                .style(move |_| frame(line, line, 0.)),
            footer
        ])
        .id("upgrade-panel")
        .width(508)
        .max_height(self.size.height - 24.)
        .style(move |_| container::Style {
            text_color: Some(ink),
            ..frame(background, line, 16.)
        })
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_choices_only_select_and_are_locked_while_saving() {
        let mut shell = Shell::with_demo(false);
        shell.migration = Some(crate::storage::library::MigrationRequired {
            path: "/fixture/Library".into(),
            id: crate::domain::ids::LibraryId::new(),
        });
        assert_eq!(shell.upgrade_choice, UpgradeChoice::Here);
        for choice in UpgradeChoice::ALL {
            let _ = shell.update(Message::SelectUpgrade(choice));
            assert_eq!(shell.focus, Some(Focus::UpgradeOption(choice)));
            assert!(shell.migration.is_some() && !shell.nav.saving);
            let _ = shell.view();
            let controls = shell.accessible.borrow();
            assert_eq!(controls.len(), 4);
            assert!(controls.values().all(|entry| entry.control.enabled
                && matches!(
                    entry.action,
                    Message::SelectUpgrade(_) | Message::ContinueUpgrade
                )));
        }
        shell.nav.saving = true;
        let _ = shell.update(Message::SelectUpgrade(UpgradeChoice::Here));
        assert_eq!(shell.upgrade_choice, UpgradeChoice::Other);
        let _ = shell.view();
        let controls = shell.accessible.borrow();
        assert_eq!(controls.len(), 4);
        assert!(controls.values().all(|entry| !entry.control.enabled));
    }
}
