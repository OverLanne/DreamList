use super::*;
use iced::widget::Space;
use iced::widget::column;

const THUMB_WIDTH: f32 = 66.;
const THUMB_GAP: f32 = 8.;
const MORE_WIDTH: f32 = 48.;

fn thumbnail_count(width: f32, count: usize) -> usize {
    let pitch = THUMB_WIDTH + THUMB_GAP;
    if count as f32 * pitch - THUMB_GAP <= width {
        count
    } else {
        ((width - MORE_WIDTH) / pitch).floor() as usize
    }
}

impl Shell {
    pub(super) fn link_editing(&self) -> bool {
        self.editing && self.nav.dialog.is_none() && self.card_section == 1
    }

    fn cascade<'a>(
        &self,
        index: usize,
        child: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        motion(MotionFx::Cascade(self.cascade_ms, index), child)
    }

    fn tag_row(&self) -> Element<'_, Message> {
        let mut tags = row![].spacing(6);
        for tag in self
            .tags
            .iter()
            .chain(&self.pending_tags)
            .filter(|t| self.selected_tags.contains(&t.id))
        {
            let id = tag.id;
            tags = tags.push(if self.editing {
                self.tag_chip(
                    &tag.name,
                    Focus::Tag(id),
                    Message::ToggleTag(id),
                    true,
                    true,
                )
            } else {
                self.tag_chip(
                    &tag.name,
                    Focus::TagFilter(id),
                    Message::TagFilter(id),
                    false,
                    false,
                )
            });
        }
        if self.editing {
            tags = tags.push(
                button(
                    row![Icon::New.inline(13.), text("Тег").size(13)]
                        .spacing(4)
                        .align_y(iced::Alignment::Center),
                )
                .on_press(Message::CardSection(4))
                .style(tokens::note_card)
                .padding(7),
            );
        }
        scrollable(tags)
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::hidden(),
            ))
            .height(40)
            .width(Fill)
            .into()
    }

    fn collection_name(&self) -> &str {
        self.tabs
            .iter()
            .find(|tab| self.memberships.contains(&tab.id))
            .map_or("Без коллекции", |tab| tab.name.as_str())
    }

    fn facts(&self) -> Element<'_, Message> {
        let date = row![
            Icon::Calendar.view().width(16).height(16),
            text(&self.date_input).size(13)
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let category = row![
            Icon::Folder.view().width(16).height(16),
            container(text(self.collection_name()).size(13))
                .max_height(19)
                .clip(true)
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        button(
            row![date, iced::widget::rule::vertical(1), category]
                .height(20)
                .spacing(14)
                .align_y(iced::Alignment::Center),
        )
        .padding([9, 14])
        .on_press(Message::CardSection(3))
        .style(tokens::note_card)
        .into()
    }

    fn pane_width(&self) -> f32 {
        (self.size.width - 40.).min(940.) - 198. - 1. - 36.
    }

    pub(super) fn visible_thumbnails(&self) -> usize {
        let count = self.media.items.len();
        let tools = if self.editing { 48. } else { 0. }
            + if self.import_cancel.is_some() {
                48.
            } else {
                0.
            };
        thumbnail_count(self.pane_width() - tools, count)
    }

    fn description_section(&self) -> Element<'_, Message> {
        let mut content = column![].spacing(10);
        if self.editing {
            content = content.push(self.cascade(0, self.card_title_input().size(22).width(Fill)));
        } else if !self.title.trim().is_empty() {
            content = content.push(
                self.cascade(
                    0,
                    container(scrollable(text(&self.title).size(26)).height(iced::Length::Shrink))
                        .id("card-title-view")
                        .max_height(76),
                ),
            );
        }
        content = content.push(self.cascade(1, self.facts()));
        if self.editing || !self.selected_tags.is_empty() {
            content = content.push(self.cascade(2, self.tag_row()));
        }
        if self.editing {
            content = content.push(self.cascade(3, self.format_toolbar()));
        }
        let document = Space::new();
        content = content.push(
            self.cascade(
                4,
                motion(
                    MotionFx::Hover,
                    container(
                        container(document)
                            .id("description")
                            .width(Fill)
                            .height(Fill),
                    )
                    .id("description-frame")
                    .height(Fill)
                    .width(Fill)
                    .padding(4)
                    .style(move |theme| {
                        let mut style = tokens::panel(theme);
                        if self.editing {
                            let field =
                                tokens::input(theme, iced::widget::text_input::Status::Active);
                            style.background = Some(field.background);
                            style.border = field.border;
                            if self.focus == Some(Focus::Description) {
                                style.border.color = theme.palette().primary;
                                style.border.width = 2.;
                            }
                        }
                        style
                    }),
                ),
            ),
        );
        let mut strip = row![].align_y(iced::Alignment::Center).spacing(8);
        let visible = self.visible_thumbnails();
        for item in self.media.items.iter().take(visible) {
            strip = strip.push(
                button(self.attachment_thumbnail(
                    item.id,
                    THUMB_WIDTH,
                    46.,
                    iced::ContentFit::Cover,
                ))
                .padding(0)
                .style(tokens::note_card)
                .on_press(Message::MediaOpen(item.id)),
            );
        }
        if self.editing {
            strip = strip.push(self.action(
                labels::PRIKREPIT_FOTO_ILI_VIDEO,
                Focus::MediaAttach,
                Message::MediaAttach,
                false,
            ));
        }
        if self.media.items.len() > visible {
            strip = strip.push(
                self.accessible_control(
                    "more-attachments".into(),
                    labels::NOTE_ALL_ATTACHMENTS,
                    !self.nav.saving,
                    Message::CardSection(2),
                    button(
                        container(text(format!("+{}", self.media.items.len() - visible)).size(14))
                            .center_x(Fill)
                            .center_y(46),
                    )
                    .padding(0)
                    .width(MORE_WIDTH)
                    .on_press_maybe((!self.nav.saving).then_some(Message::CardSection(2)))
                    .style(tokens::note_card),
                ),
            );
        }
        if self.import_cancel.is_some() {
            strip = strip.push(self.action(
                labels::OTMENIT_IMPORT,
                Focus::MediaCancel,
                Message::MediaCancel,
                false,
            ));
        }
        if !self.import_status.is_empty() {
            content = content.push(
                container(self.media_import_indicator())
                    .max_height(38)
                    .clip(true),
            );
        }
        content.push(self.cascade(5, strip)).height(Fill).into()
    }

    fn properties_section(&self) -> Element<'_, Message> {
        let mut date = column![text(labels::DATA_I_VREMYA_ZAPISI).size(13)].spacing(10);
        let mut category = column![text(labels::KOLLEKTSIYA).size(13)].spacing(10);
        if self.editing {
            date = date.push(
                row![
                    text_input(labels::DD_MM_GGGG_CHCH_MM, &self.date_input)
                        .id("date")
                        .style(tokens::input)
                        .padding(8)
                        .size(13)
                        .on_input_maybe(
                            (!self.nav.saving).then_some(Message::Date as fn(String) -> Message),
                        )
                        .on_submit_maybe((!self.nav.saving).then_some(Message::DateNormalize)),
                    self.action(labels::KALENDAR, Focus::Calendar, Message::Calendar, false),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            );

            if self.memberships.len() > 1 {
                category =
                    category.push(text(labels::VYBERITE_ODNU_KOLLEKTSIYU_DLYA_ETOY).size(13));
            }
            let mut memberships = row![].spacing(8).width(Fill);
            for tab in &self.tabs {
                memberships = memberships.push(self.action(
                    &tab.name,
                    Focus::Membership(tab.id),
                    Message::ToggleTab(tab.id),
                    self.memberships.as_slice() == [tab.id],
                ));
            }
            category = category.push(memberships.wrap().vertical_spacing(8));
        } else {
            date = date.push(text(&self.date_input).size(17));
            category = category.push(text(self.collection_name()).size(17));
        }
        scrollable(
            column![
                self.cascade(0, text("Свойства").size(22)),
                self.cascade(
                    1,
                    container(date)
                        .id("property-date")
                        .padding(16)
                        .width(Fill)
                        .style(tokens::card_frame)
                ),
                self.cascade(
                    2,
                    container(category)
                        .id("property-category")
                        .padding(16)
                        .width(Fill)
                        .style(tokens::card_frame)
                ),
                self.cascade(3, self.tag_row())
            ]
            .spacing(18)
            .padding(iced::Padding::default().right(crate::ui::effects::CASCADE_SHIFT)),
        )
        .into()
    }
    fn notes_section_view(&self) -> Element<'_, Message> {
        if self.editing {
            return scrollable(
                column![
                    self.cascade(0, text(labels::TEGI).size(22)),
                    self.cascade(1, self.edit_tag_panel())
                ]
                .spacing(16)
                .padding(iced::Padding::default().right(crate::ui::effects::CASCADE_SHIFT)),
            )
            .into();
        }
        let mut notes = column![].spacing(8);
        if let Some(entries) = &self.notes {
            for note in &entries.items {
                let focus = Focus::NoteOpen(Some(note.id));
                let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
                notes = notes.push(
                    self.accessible_control(
                        format!("note:{}", note.id),
                        &labels::format_label!(FORMAT_ZAMETKA [], note.document.plain_preview(80)),
                        !self.nav.saving,
                        Message::NoteOpen(Some(note.id)),
                        button(
                            container(text(note.document.plain_preview(120)).size(13))
                                .height(54)
                                .clip(true),
                        )
                        .width(Fill)
                        .on_press(Message::NoteOpen(Some(note.id)))
                        .style(move |theme, status| {
                            let mut style = tokens::note_card(theme, status);
                            if focused {
                                style.border.color = theme.palette().primary;
                            }
                            style
                        }),
                    ),
                );
            }
        }
        scrollable(
            column![
                self.cascade(0, text(labels::ZAMETKI).size(22)),
                self.cascade(1, notes),
                self.cascade(
                    2,
                    button(
                        row![Icon::New.inline(14.), text("Заметка").size(14)]
                            .spacing(4)
                            .align_y(iced::Alignment::Center)
                    )
                    .padding(10)
                    .on_press_maybe(
                        (self.notes.is_some() && !self.nav.saving)
                            .then_some(Message::NoteOpen(None))
                    )
                    .style(tokens::note_card)
                )
            ]
            .spacing(16)
            .padding(iced::Padding::default().right(crate::ui::effects::CASCADE_SHIFT)),
        )
        .into()
    }

    pub(super) fn card_overlay(&self, overlay: Overlay) -> Element<'_, Message> {
        let saved = match overlay {
            Overlay::Card(id) => self.cards.iter().find(|c| c.manifest.id == id),
            _ => None,
        };
        let caption = saved.map_or_else(
            || labels::NOVAYA_KARTOCHKA.to_string(),
            |card| {
                let number = if self.editing {
                    card.manifest.number.get()
                } else {
                    self.collection_numbers()
                        .get(&card.manifest.id)
                        .copied()
                        .unwrap_or(card.manifest.number.get())
                };
                if self.editing {
                    format!("Правка № {number}")
                } else {
                    format!("№ {number}")
                }
            },
        );
        let mut heading = row![].align_y(iced::Alignment::Center).spacing(12);
        if !self.editing && !self.link_history.is_empty() {
            heading = heading.push(self.action(
                labels::VERNUT_SYA_K_PREDYDUSHCHEY_KARTOCHKE,
                Focus::LinkBack,
                Message::LinkBack,
                true,
            ));
        }
        let heading_title = if self.card_section == 0 {
            labels::OPISANIE.to_owned()
        } else {
            use unicode_segmentation::UnicodeSegmentation;
            let mut letters = self.title.graphemes(true);
            let mut short: String = letters.by_ref().take(42).collect();
            if letters.next().is_some() {
                short.push('…');
            }
            short
        };
        heading = heading
            .push(Icon::Moon.view().width(18).height(18))
            .push(text(caption).size(16))
            .push(
                container(text(heading_title).size(15))
                    .center_x(Fill)
                    .max_height(22)
                    .clip(true),
            )
            .push(self.action(
                labels::ZAKRYT,
                Focus::Close,
                Message::Navigate(Intent::Close),
                false,
            ));
        let incoming = self.incoming_for(overlay);
        let section = self.card_section;
        let mut tabs = column![].spacing(8);
        if let Some(id) = self.note_cover_id()
            && let Some(handle) = self.media.posters.get(&id).or_else(|| {
                saved
                    .filter(|card| {
                        card.manifest
                            .cover
                            .or_else(|| card.manifest.media.first().map(|item| item.id))
                            == Some(id)
                    })
                    .and_then(|card| self.covers.get(&card.manifest.id))
            })
        {
            let cover = crate::ui::poster::Poster {
                handle: handle.clone(),
                size: Size::new(
                    170.,
                    if self.editing {
                        110.
                    } else {
                        self.media
                            .items
                            .iter()
                            .find(|m| m.id == id)
                            .map_or(110., |m| 170. * m.height as f32 / m.width.max(1) as f32)
                            .max(1.)
                    },
                ),
                fit: if self.editing {
                    iced::ContentFit::Cover
                } else {
                    iced::ContentFit::Contain
                },
                radius: 10.,
            };
            let cover = motion(MotionFx::Photo(format!("{:?}", handle.id())), cover);
            let action = if self.editing {
                Message::CardSection(2)
            } else {
                Message::MediaOpen(id)
            };
            tabs = tabs.push(
                container(
                    self.accessible_control(
                        format!("note-banner:{id}"),
                        if self.editing {
                            labels::VYBRAT_OBLOZHKU
                        } else {
                            labels::PROSMOTRET_VLOZHENIE
                        },
                        !self.nav.saving,
                        action.clone(),
                        button(cover)
                            .padding(0)
                            .width(Fill)
                            .style(tokens::note_card)
                            .on_press_maybe((!self.nav.saving).then_some(action)),
                    ),
                )
                .id("note-cover-banner")
                .width(Fill),
            );
        }
        let names = [
            labels::OPISANIE.to_owned(),
            format!("Связи · {}", self.outgoing.len() + incoming.len()),
            format!("Медиа · {}", self.media.items.len()),
            "Свойства".into(),
            if self.editing {
                labels::TEGI.to_owned()
            } else {
                format!(
                    "Заметки · {}",
                    self.notes.as_ref().map_or(0, |n| n.items.len())
                )
            },
        ];
        for (i, name) in names.iter().enumerate() {
            let i = i as u8;
            let tab = self.action(
                name,
                Focus::CardSection(i),
                Message::CardSection(i),
                section == i,
            );
            tabs = tabs.push(motion(
                MotionFx::SectionMarker(self.cascade_ms, self.previous_section, i, section),
                tab,
            ));
        }
        let content = match section {
            1 => self.links_section(&incoming),
            2 => self.media_section(),
            3 => self.properties_section(),
            4 => self.notes_section_view(),
            _ => self.description_section(),
        };
        let mut footer = row![].spacing(8).align_y(iced::Alignment::Center);
        if self.editing {
            if self.nav.saving {
                footer = footer.push(text(labels::SOKHRANENIE));
            }
            footer = footer
                .push(Space::new().width(Fill))
                .push(self.action("Отменить", Focus::CancelEdit, Message::CancelEdit, false))
                .push(self.action(labels::SOKHRANIT, Focus::Save, Message::Save, true));
        } else {
            if let Some(card) = saved {
                let manifest = &card.manifest;
                let progress = self.card_timestamp_motion.value();
                let opacity = (2. * progress - 1.).abs();
                let (label, date, style) = if progress >= 0.5 {
                    (
                        labels::SOZDANO,
                        manifest.created_at,
                        iced::font::Style::Normal,
                    )
                } else {
                    (
                        labels::IZMENENO,
                        manifest.updated_at,
                        iced::font::Style::Italic,
                    )
                };
                let date = date.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M");
                footer = footer.push(
                    mouse_area(
                        container(
                            text(format!("{label} {date}"))
                                .size(12)
                                .font(iced::Font {
                                    style,
                                    ..crate::ui::fonts::FAMILY
                                })
                                .color(tokens::muted(self.light_theme).scale_alpha(opacity)),
                        )
                        .id("card-timestamp")
                        .align_left(Fill)
                        .center_y(20),
                    )
                    .on_enter(Message::CardTimestampHover(true))
                    .on_exit(Message::CardTimestampHover(false)),
                );
            }
            if self.notes.is_some() {
                footer = footer.push(self.action(
                    labels::DOBAVIT_ZAMETKU,
                    Focus::NoteOpen(None),
                    Message::NoteOpen(None),
                    false,
                ));
            }
            if !self.demo
                && let Overlay::Card(id) = overlay
            {
                footer = footer.push(self.action(
                    labels::PEREMESTIT_V_KORZINU_2,
                    Focus::DeleteCard,
                    Message::TrashRequest(id, TrashAction::Trash),
                    false,
                ));
            }
            footer = footer.push(self.action("Изменить", Focus::Edit, Message::Edit, true));
        }
        let panel = container(column![
            container(heading).padding([8, 16]),
            iced::widget::rule::horizontal(1),
            row![
                container(scrollable(tabs).height(Fill))
                    .padding(14)
                    .width(198)
                    .height(Fill)
                    .style(|theme: &iced::Theme| container::Style {
                        background: Some(theme.palette().text.scale_alpha(0.045).into()),
                        ..Default::default()
                    }),
                iced::widget::rule::vertical(1),
                // Keep the settled content width, but allow the scrolling
                // sections to paint through the right inset during entry.
                container(content)
                    .padding(iced::Padding::new(18.).right(if matches!(section, 3 | 4) {
                        18. - crate::ui::effects::CASCADE_SHIFT
                    } else {
                        18.
                    }))
                    .width(Fill)
                    .height(Fill)
            ]
            .height(Fill),
            iced::widget::rule::horizontal(1),
            container(footer).padding([10, 16])
        ])
        .id("card-panel")
        .width((self.size.width - 40.).min(940.))
        .height((self.size.height - 46.).min(700.))
        .style(tokens::panel);
        let mut layers = stack![self.backdrop_with(panel.into(), Message::Navigate(Intent::Close))];

        if self.note_editor.is_some() {
            self.accessible.borrow_mut().clear();
            let editor = container(
                column![
                    text(labels::ZAMETKA).size(20),
                    self.format_toolbar(),
                    container(iced::widget::Space::new().width(Fill).height(Fill))
                        .id("note-document")
                        .width(Fill)
                        .height((self.size.height * 0.38).min(286.))
                        .style(tokens::panel),
                    self.action(
                        labels::SOKHRANIT_ZAMETKU,
                        Focus::NoteCommit,
                        Message::NoteCommit,
                        true
                    ),
                ]
                .spacing(12),
            )
            .width((self.size.width - 32.).clamp(320., 540.))
            .padding(20)
            .style(tokens::panel);
            layers = layers.push(self.backdrop_with(editor.into(), Message::NoteCommit));
        }
        if let Some(end) = self.note_notice {
            layers = layers.push(motion(
                MotionFx::Notice(end, labels::ZAMETKA_SOKHRANENA.to_string()),
                container(
                    container(text(labels::ZAMETKA_SOKHRANENA))
                        .padding(12)
                        .style(tokens::panel),
                )
                .width(Fill)
                .align_right(Fill)
                .padding(20),
            ));
        }
        layers.into()
    }
    fn link_tile(&self, id: CardId, add: bool, width: f32) -> Element<'_, Message> {
        let card = self.cards.iter().find(|c| c.manifest.id == id);
        let muted = tokens::muted(self.light_theme);
        let (title, caption) = if let Some(c) = card {
            (
                c.manifest.title.clone().unwrap_or_default(),
                format!(
                    "№ {} · {}",
                    c.manifest.number.get(),
                    c.manifest.dream_at.format("%d.%m.%Y")
                ),
            )
        } else if let Some(c) = self.trashed_links.iter().find(|c| c.id == id) {
            (
                c.title.clone().unwrap_or_default(),
                format!("№ {} · В корзине", c.number.get()),
            )
        } else {
            (
                labels::SVYAZANNAYA_KARTOCHKA_NEDOSTUPNA.into(),
                String::new(),
            )
        };
        let image: Element<'_, Message> = if let Some(handle) = self.covers.get(&id) {
            crate::ui::poster::Poster {
                handle: handle.clone(),
                size: Size::new(width - 14., 93.),
                fit: iced::ContentFit::Cover,
                radius: 9.,
            }
            .into()
        } else {
            container(Icon::FileText.view().width(26).height(26))
                .center_x(Fill)
                .center_y(93)
                .style(tokens::card_frame)
                .into()
        };
        let (action, icon, focus) = if add {
            (Message::LinkAdd(id), Icon::New, Focus::LinkAdd(id))
        } else if self.editing {
            (Message::LinkRemove(id), Icon::Minus, Focus::LinkRemove(id))
        } else {
            (Message::Related(id), Icon::Next, Focus::Related(id))
        };
        let enabled = !self.nav.saving && (card.is_some() || self.editing && !self.incoming_links);
        let icon = if card.is_none() && (!self.editing || self.incoming_links) {
            Icon::Discard
        } else {
            icon
        };
        let focused = self.keyboard_focus && self.focus == Some(focus);
        let name = format!(
            "{} {caption} {title}",
            if add {
                "Добавить связь"
            } else if self.editing {
                "Убрать связь"
            } else {
                "Открыть"
            }
        );
        let line = row![
            column![
                container(text(title).size(13).font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..crate::ui::fonts::FAMILY
                }))
                .max_height(38)
                .clip(true),
                text(caption).size(12).color(muted)
            ]
            .spacing(3)
            .width(Fill),
            icon.view().width(16).height(16)
        ]
        .align_y(iced::Alignment::Center);
        self.accessible_control(
            format!("link:{id}"),
            &name,
            enabled,
            action.clone(),
            button(column![image, line].spacing(8))
                .width(width)
                .padding(7)
                .style(move |theme, status| {
                    let mut style = tokens::control(theme, status, false, focused);
                    style.border = tokens::panel(theme).border;
                    style.background = tokens::chip_surface(theme).background;
                    if enabled {
                        style.text_color = theme.palette().text;
                    }
                    if focused
                        || matches!(status, button::Status::Hovered | button::Status::Pressed)
                    {
                        style.border.color = theme.palette().primary;
                    }
                    style
                })
                .on_press_maybe(enabled.then_some(action)),
        )
    }
    fn links_section(&self, incoming: &[CardId]) -> Element<'_, Message> {
        let links = if self.incoming_links {
            incoming
        } else {
            &self.outgoing
        };
        let current = match self.nav.overlay {
            Some(Overlay::Card(id)) => self
                .cards
                .iter()
                .find(|c| c.manifest.id == id)
                .map(|card| format!("№ {}", card.manifest.number.get())),
            _ => None,
        }
        .unwrap_or_else(|| labels::NOVAYA_KARTOCHKA.to_string());
        let route = if self.incoming_links {
            format!("Другие карточки → {current}")
        } else {
            format!("{current} → Другие карточки")
        };
        let muted = tokens::muted(self.light_theme);
        let heading = row![
            container(text(labels::SVYAZI).size(22))
                .id("links-title")
                .width(Fill),
            self.link_directions(incoming.len())
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        let mut body = column![
            self.cascade(
                1,
                container(text(route).size(14).color(tokens::accent(self.light_theme)))
                    .center_x(Fill)
                    .padding(8)
                    .style(|theme: &iced::Theme| container::Style {
                        background: Some(theme.palette().primary.scale_alpha(0.11).into()),
                        border: iced::Border::default().rounded(10),
                        ..Default::default()
                    })
            ),
            self.cascade(2, text("СВЯЗАННЫЕ КАРТОЧКИ").size(12).color(muted))
        ]
        .spacing(12);
        // Leave room for the scroll bar. Fit one to three tiles per row.
        let available = (self.size.width - 40.).min(940.) - 198. - 36. - 16.;
        let tile_width = |count: usize| {
            if count <= 1 {
                return available.min(220.);
            }
            let cols = (((available + 12.) / 182.).floor() as usize).clamp(1, count.min(3)) as f32;
            ((available + 12.) / cols).floor() - 12.
        };
        let width = tile_width(links.len());
        let mut tiles = row![].spacing(12);
        for (i, id) in links.iter().enumerate() {
            tiles = tiles.push(self.cascade(3 + i, self.link_tile(*id, false, width)));
        }
        if links.is_empty() {
            tiles =
                tiles.push(self.cascade(3, text(labels::SVYAZEY_POKA_NET).size(14).color(muted)));
        }
        body = body.push(tiles.wrap().vertical_spacing(12));
        if self.editing {
            let mut choices = row![].spacing(12);
            let mut candidates = self.link_candidates();
            let matches: Vec<_> = candidates.by_ref().take(100).collect();
            let count = matches.len() + candidates.count();
            let width = tile_width(count);
            for (i, card) in matches.into_iter().enumerate() {
                choices = choices.push(motion(
                    MotionFx::Item(i),
                    self.link_tile(card.manifest.id, true, width),
                ));
            }
            body = body
                .push(self.cascade(4, text("ДОБАВИТЬ СВЯЗЬ").size(12).color(muted)))
                .push(
                    self.cascade(
                        5,
                        text_input(labels::PO_NAZVANIYU_OPISANIYU_ILI, &self.link_search)
                            .id("link-search")
                            .style(tokens::input)
                            .padding(10)
                            .on_input_maybe(
                                (!self.nav.saving)
                                    .then_some(Message::LinkSearch as fn(String) -> Message),
                            ),
                    ),
                );
            if count == 0 {
                body = body.push(
                    text(labels::PODKHODYASHCHIKH_KARTOCHEK_NET)
                        .size(14)
                        .color(muted),
                );
            } else {
                body = body
                    .push(
                        text(labels::format_label!(FORMAT_NAYDENO_2[count]))
                            .size(12)
                            .color(muted),
                    )
                    .push(self.cascade(5, choices.wrap().vertical_spacing(12)));
            }
        }
        column![
            self.cascade(0, heading),
            scrollable(
                container(body)
                    .width(Fill)
                    .padding(iced::Padding::default().right(12))
            )
            .height(Fill)
        ]
        .spacing(12)
        .into()
    }
    fn media_section(&self) -> Element<'_, Message> {
        let selected = self.attachment_selection();
        let cover = self.note_cover_id();
        let muted = tokens::muted(self.light_theme);
        let mut heading = row![
            text("Фото и видео").size(22).width(Fill),
            text(format!("{} / 20", self.media.items.len()))
                .size(13)
                .color(muted)
        ]
        .align_y(iced::Alignment::Center)
        .spacing(8);
        if self.editing {
            heading = heading.push(self.action(
                labels::PRIKREPIT_FOTO_ILI_VIDEO,
                Focus::MediaAttach,
                Message::MediaAttach,
                false,
            ));
        }
        if self.import_cancel.is_some() {
            heading = heading.push(self.action(
                labels::OTMENIT_IMPORT,
                Focus::MediaCancel,
                Message::MediaCancel,
                false,
            ));
        }
        let layouts = row![
            self.action(
                labels::NOTE_MEDIA_GRID,
                Focus::AttachmentLayout(true),
                Message::AttachmentLayout(true),
                self.attachment_grid
            ),
            self.action(
                labels::NOTE_MEDIA_LIST,
                Focus::AttachmentLayout(false),
                Message::AttachmentLayout(false),
                !self.attachment_grid
            )
        ]
        .spacing(2);
        let mut switch = row![
            container(motion(
                MotionFx::Rail(usize::from(!self.attachment_grid)),
                layouts
            ))
            .padding(3),
            Space::new().width(Fill)
        ]
        .align_y(iced::Alignment::Center);
        if let Some(id) = selected {
            switch = switch.push(self.action(
                labels::NOTE_OPEN_MEDIA,
                Focus::MediaOpen(id),
                Message::MediaOpen(id),
                false,
            ));
        }
        let mut body = iced::widget::column![
            self.cascade(0, heading),
            self.cascade(1, container(switch).id("note-attachments-switch"))
        ]
        .spacing(10);
        if !self.import_status.is_empty() {
            body = body.push(self.media_import_indicator());
        }
        let mut tiles = row![].spacing(18);
        let mut list = iced::widget::column![].spacing(8);
        // Two columns, with 7 px padding around the grid and room for the scrollbar.
        let tile_width = ((self.pane_width() - 14. - 18. - 14.) / 2.).floor();
        for (i, item) in self.media.items.iter().enumerate() {
            let id = item.id;
            let active = Some(id) == selected;
            let marked = cover == Some(id);
            let protected = self
                .media
                .quality
                .get(&id)
                .is_some_and(|d| d.mode == crate::storage::media_quality::Mode::Original);
            let video = item.kind == crate::domain::model::MediaKind::Video;
            let duration = item.duration_ms.filter(|_| video);
            let caption = match duration {
                Some(d) => format!("{}:{:02}", d / 60000, d / 1000 % 60),
                None if video => labels::VIDEO.into(),
                None => labels::FOTO.into(),
            };
            let accessible_name = format!(
                "{} · {}{}{}{}",
                item.original_name,
                if duration.is_some() {
                    "Видео · "
                } else {
                    ""
                },
                caption,
                if marked { " · Обложка" } else { "" },
                if protected {
                    " · Исходное качество"
                } else {
                    ""
                }
            );
            let enabled = !self.nav.saving;
            let focused = self.keyboard_focus && self.focus == Some(Focus::MediaSelect(id));
            let action = Message::MediaSelect(id);
            let shield = || {
                Icon::Shield
                    .view()
                    .width(15)
                    .height(15)
                    .style(|theme: &iced::Theme, _| iced::widget::svg::Style {
                        color: Some(theme.palette().primary),
                    })
            };
            let thumb = self.attachment_thumbnail(
                id,
                if self.attachment_grid {
                    tile_width - 10.
                } else {
                    86.
                },
                if self.attachment_grid { 109. } else { 57. },
                iced::ContentFit::Cover,
            );
            let thumb: Element<'_, Message> = if video || self.attachment_grid {
                let mut badges = row![].spacing(5).align_y(iced::Alignment::Center);
                if self.attachment_grid && marked {
                    badges =
                        badges.push(Icon::StarFilled.tinted(12., tokens::accent(self.light_theme)));
                }
                if self.attachment_grid && protected {
                    badges = badges.push(shield());
                }
                if video {
                    badges = badges.push(Icon::Play.inline(11.));
                }
                badges = badges.push(text(caption).size(11));
                stack![
                    thumb,
                    container(container(badges).padding([3, 6]).style(tokens::panel))
                        .padding(if self.attachment_grid { 7 } else { 4 })
                        .align_right(Fill)
                        .align_bottom(Fill)
                ]
                .into()
            } else {
                thumb
            };
            if self.attachment_grid {
                let tile = button(thumb)
                    .width(tile_width)
                    .padding(5)
                    .on_press_maybe(enabled.then_some(action.clone()))
                    .style(move |theme, status| {
                        let mut style = tokens::control(theme, status, false, focused);
                        if active {
                            style.border.color = theme.palette().primary;
                            style.border.width = 2.;
                        }
                        style.border.radius = 14.into();
                        style
                    });
                tiles = tiles.push(motion(
                    MotionFx::Item(i),
                    self.accessible_control(
                        format!("attachment:{id}"),
                        &accessible_name,
                        enabled,
                        action,
                        tile,
                    ),
                ));
            } else {
                let mut title = row![
                    container(
                        text(item.original_name.clone())
                            .size(14)
                            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    )
                    .max_height(35)
                    .max_width((self.pane_width() - 320.).min(358.))
                    .clip(true)
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center);
                if marked {
                    title = title.push(
                        row![
                            Icon::StarFilled.tinted(12., tokens::accent(self.light_theme)),
                            text("Обложка")
                                .size(12)
                                .color(tokens::accent(self.light_theme))
                        ]
                        .align_y(iced::Alignment::Center)
                        .spacing(4),
                    );
                }
                if protected {
                    title = title.push(shield());
                }
                let bytes = match self.media.payloads.get(&id) {
                    Some(crate::storage::card::MediaPayload::File { bytes, .. }) => Some(*bytes),
                    Some(crate::storage::card::MediaPayload::Bytes(b)) => Some(b.len() as u64),
                    None => self.media_sizes.get(&id).copied(),
                };
                let size = bytes
                    .map(|n| {
                        if n < 1048576 {
                            format!(" · {} КБ", n.div_ceil(1024))
                        } else {
                            format!(" · {:.1} МБ", n as f64 / 1048576.).replace('.', ",")
                        }
                    })
                    .unwrap_or_default();
                let file = button(
                    container(
                        iced::widget::column![
                            title,
                            text(format!("{} × {}{size}", item.width, item.height))
                                .size(12)
                                .color(muted)
                        ]
                        .spacing(4)
                        .width(Fill),
                    )
                    .center_y(57),
                )
                .padding(0)
                .height(57)
                .width(Fill)
                .on_press_maybe(enabled.then_some(action.clone()))
                .style(|theme: &iced::Theme, status| button::Style {
                    text_color: if matches!(status, button::Status::Hovered) {
                        theme.palette().primary
                    } else {
                        theme.palette().text
                    },
                    ..Default::default()
                });
                let select = self.accessible_control(
                    format!("attachment:{id}"),
                    &accessible_name,
                    enabled,
                    action,
                    file,
                );
                let open = self.accessible_control(
                    format!("attachment-open:{id}"),
                    &format!("{} {}", labels::NOTE_OPEN_MEDIA, item.original_name),
                    enabled,
                    Message::MediaOpen(id),
                    framed_icon(
                        labels::NOTE_OPEN_MEDIA,
                        if video { Icon::Play } else { Icon::ZoomIn },
                        enabled.then_some(Message::MediaOpen(id)),
                        self.keyboard_focus && self.focus == Some(Focus::MediaOpen(id)),
                    ),
                );
                let preview = button(thumb)
                    .padding(0)
                    .style(tokens::note_card)
                    .on_press_maybe(enabled.then_some(Message::MediaOpen(id)));
                list = list.push(motion(
                    MotionFx::Item(i),
                    container(
                        row![preview, select, open]
                            .spacing(10)
                            .align_y(iced::Alignment::Center),
                    )
                    .padding(9)
                    .width(Fill)
                    .style(move |theme| {
                        let mut style = tokens::panel(theme);
                        if active || focused {
                            style.border.color = theme.palette().primary;
                        }
                        if focused {
                            style.border.width = 2.;
                        }
                        if active {
                            style.background =
                                Some(theme.palette().primary.scale_alpha(0.10).into());
                        }
                        style
                    }),
                ));
            }
        }
        let entries: Element<'_, Message> = if self.media.items.is_empty() {
            text("Вложений пока нет").size(14).color(muted).into()
        } else if self.attachment_grid {
            tiles.wrap().vertical_spacing(18).into()
        } else {
            list.into()
        };
        body = body.push(
            self.cascade(
                2,
                scrollable(container(entries).padding(7).width(Fill))
                    .id("note-attachments-scroll")
                    .height(Fill)
                    .width(Fill),
            ),
        );
        if let Some(id) = selected {
            body = body
                .push(iced::widget::rule::horizontal(1))
                .push(self.cascade(3, self.media_actions(id)));
            if let Some(shield) = self.quality_shield(id) {
                body = body.push(self.cascade(4, shield));
            }
        }
        body.height(Fill).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnail_strip_reserves_counter_only_for_overflow() {
        for width in 300..900 {
            for count in 0..=20 {
                let width = width as f32;
                let n = thumbnail_count(width, count);
                assert!(n <= count);
                let used = n as f32 * (THUMB_WIDTH + THUMB_GAP);
                if n == count {
                    assert!(used - THUMB_GAP <= width);
                } else {
                    assert!(used + MORE_WIDTH <= width);
                    assert!(used + MORE_WIDTH + THUMB_WIDTH + THUMB_GAP > width);
                    assert!(count as f32 * (THUMB_WIDTH + THUMB_GAP) - THUMB_GAP > width);
                }
            }
        }
    }
}
