use super::*;
use crate::ui::card_layout::{CARD_WIDTH, ViewMode};
use iced::widget::column;
use iced::{Alignment::Center, Color, widget::Space};

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub columns: usize,
    pub gap: f32,
    pub width: f32,
    pub height: f32,
    pub stride: f32,
}

impl Shell {
    pub(super) const RAIL_WIDTH: f32 = 20.;

    // Drawing, keyboard reveal, scroll anchors and group jumps share exactly one geometry.
    pub(super) fn catalog_grid(&self, padding: f32) -> Grid {
        let gutter = if self.grouped { 56. } else { 0. };
        let available = (self.size.width - self.catalog_padding(padding).x() - gutter).max(1.);
        let (columns, gap) = self.notes_view.grid(available, tokens::GAP);
        let width = if self.notes_view == ViewMode::Cards {
            CARD_WIDTH
        } else {
            (available - gap * (columns - 1) as f32) / columns as f32
        };
        let height = match self.notes_view {
            ViewMode::Cards => CARD_WIDTH * (2.5 - 0.9 * self.density.value()),
            ViewMode::Compact => 118.,
            ViewMode::List => 76.,
        };
        let stride = height
            + if self.notes_view == ViewMode::Cards {
                tokens::GAP
            } else {
                gap
            };
        Grid {
            columns,
            gap,
            width,
            height,
            stride,
        }
    }

    pub(super) fn timeline_rail(
        first: bool,
        last: bool,
        color: Color,
        marker: Option<Element<'static, Message>>,
    ) -> Element<'static, Message> {
        let segment = |hidden: bool| {
            container(Space::new())
                .width(2)
                .height(Fill)
                .style(move |theme: &iced::Theme| container::Style {
                    background: (!hidden).then(|| tokens::panel(theme).border.color.into()),
                    ..Default::default()
                })
        };
        let marker = marker.unwrap_or_else(|| {
            container(Space::new())
                .width(10)
                .height(10)
                .style(move |_| container::Style {
                    border: iced::Border::default().width(2).rounded(5).color(color),
                    ..Default::default()
                })
                .into()
        });
        column![
            segment(first),
            container(marker).center_x(Self::RAIL_WIDTH),
            segment(last)
        ]
        .align_x(Center)
        .spacing(4)
        .width(Self::RAIL_WIDTH)
        .height(76)
        .into()
    }

    pub(super) fn catalog_picture(
        cover: Option<&iced::widget::image::Handle>,
        width: f32,
        height: f32,
        compact: bool,
    ) -> Element<'static, Message> {
        let radius = if compact { tokens::RADIUS } else { 8. };
        let picture: Element<'static, Message> =
            if let Some(handle) = cover {
                crate::ui::poster::Poster {
                    handle: handle.clone(),
                    size: Size::new(width, height),
                    fit: iced::ContentFit::Cover,
                    radius,
                }
                .into()
            } else {
                container(Icon::FileText.view().width(24).height(24).style(
                    |theme: &iced::Theme, _| iced::widget::svg::Style {
                        color: Some(theme.palette().primary),
                    },
                ))
                .center_x(width)
                .center_y(height)
                .style(|theme| tokens::empty_card_gradient(theme, 0.))
                .into()
            };
        if !compact {
            return picture;
        }
        let fade = container(Space::new())
            .width(width)
            .height(height)
            .style(|theme| {
                let base = tokens::surface(theme);
                container::Style {
                    background: Some(iced::Background::Gradient(
                        iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                            .add_stop(0.52, base.scale_alpha(0.))
                            .add_stop(1., base)
                            .into(),
                    )),
                    ..Default::default()
                }
            });
        stack![picture, fade].into()
    }

    fn note_number(&self, id: CardId, number: u64, width: f32) -> Element<'static, Message> {
        let digits = number.to_string();
        let max_digits = if width > 60. { 11 } else { 6 };
        let shorten = digits.len() > max_digits;
        let size = match (width > 60., digits.len()) {
            (true, 0..=7) => 15.,
            (false, 0..=4) => 13.,
            _ => 11.,
        };
        let focus = Focus::TrashRequest(id, TrashAction::Trash);
        let progress = self.tile_delete.get(&id).map_or(0., Transition::value);
        let show_delete =
            progress >= 0.5 || self.keyboard_focus && self.focus.as_ref() == Some(&focus);
        let label: Element<'static, Message> =
            if show_delete && !self.demo && self.nav.overlay.is_none() && self.nav.dialog.is_none()
            {
                self.action(
                    labels::PEREMESTIT_V_KORZINU_2,
                    focus,
                    Message::TrashRequest(id, TrashAction::Trash),
                    false,
                )
            } else {
                container(
                    text(if shorten {
                        format!("№ …{}", &digits[digits.len() - max_digits + 2..])
                    } else {
                        format!("№ {number}")
                    })
                    .wrapping(text::Wrapping::None)
                    .size(size),
                )
                .align_right(width)
                .clip(true)
                .style(move |theme: &iced::Theme| container::Style {
                    text_color: Some(
                        theme
                            .palette()
                            .text
                            .scale_alpha((1. - 2. * progress).max(0.)),
                    ),
                    ..Default::default()
                })
                .into()
            };
        let zone = mouse_area(container(label).align_right(width).center_y(40))
            .on_enter(Message::TileDeleteHover(id, true))
            .on_exit(Message::TileDeleteHover(id, false));
        if shorten {
            crate::ui::tooltip::hint(
                zone,
                format!("№ {number}"),
                iced::widget::tooltip::Position::Top,
            )
            .into()
        } else {
            zone.into()
        }
    }

    fn note_collection(&self, card: &CardManifest, width: f32) -> Element<'static, Message> {
        let Some((index, tab)) = self
            .tabs
            .iter()
            .enumerate()
            .find(|(_, tab)| card.tabs.first() == Some(&tab.id))
        else {
            return Space::new().into();
        };
        let accent = match (self.light_theme, index % 3) {
            (true, 1) => Color::from_rgb8(29, 78, 160),
            (false, 1) => Color::from_rgb8(147, 197, 253),
            (true, 2) => Color::from_rgb8(126, 34, 180),
            (false, 2) => Color::from_rgb8(196, 181, 253),
            _ => tokens::accent(self.light_theme),
        };
        let label_width = (tab.name.chars().count() as f32 * 8.).clamp(20., (width - 36.).max(20.));
        container(
            row![
                glyph(Icon::Tag, accent),
                self.catalog_text(&tab.name, label_width, 12., accent)
            ]
            .spacing(5)
            .align_y(Center),
        )
        .padding([4, 9])
        .style(move |_| container::Style {
            background: Some(accent.scale_alpha(0.12).into()),
            border: iced::Border::default().rounded(14),
            ..Default::default()
        })
        .into()
    }

    pub(super) fn note_axis(&self) -> SortBy {
        // LIST-09 always sorts the members of each tag group by record date.
        if self.grouped {
            SortBy::DreamDate
        } else {
            self.nav.list.sort
        }
    }

    pub(super) fn condensed_note(
        &self,
        card: &SavedCard,
        layout: Grid,
        number: u64,
        index: usize,
        count: usize,
    ) -> Element<'static, Message> {
        let Grid { width, height, .. } = layout;
        let m = &card.manifest;
        let id = m.id;
        let muted = tokens::muted(self.light_theme);
        let accent = tokens::accent(self.light_theme);
        let focused = self.keyboard_focus && self.focus == Some(Focus::Card(id));
        let hover = self.motion.get(&id).map_or(0., Transition::value);
        let compact = self.notes_view == ViewMode::Compact;
        let narrow = width < 1000.;
        let image_width = if compact {
            width * 0.31
        } else if narrow {
            65.
        } else {
            76.
        };
        let picture = Self::catalog_picture(
            self.covers.get(&id),
            image_width,
            if compact { height } else { 54. },
            compact,
        );
        let title = m.title.as_deref().unwrap_or(labels::BEZ_NAZVANIYA);
        let date = text(m.dream_at.format("%d.%m.%Y").to_string())
            .size(12)
            .color(muted);
        let mut media = row![].align_y(Center).spacing(5);
        if let Some(first) = m.media.first() {
            let icon = if m.media.iter().any(|item| item.kind != first.kind) {
                Icon::Attach
            } else if first.kind == crate::domain::model::MediaKind::Video {
                Icon::Film
            } else {
                Icon::Picture
            };
            media = media
                .push(glyph(icon, muted))
                .push(text(m.media.len()).size(12).color(muted));
        }
        let body: Element<'static, Message> = if compact {
            let available = width - image_width - 34.;
            let details = column![
                row![
                    self.note_collection(m, available - 64.),
                    Space::new().width(Fill),
                    self.note_number(id, number, 60.)
                ]
                .align_y(Center),
                self.catalog_name(title, available, 16.),
                row![date, Space::new().width(Fill), media].align_y(Center)
            ]
            .width(available)
            .spacing(6);
            row![picture, container(details).center_y(height)]
                .spacing(18)
                .into()
        } else {
            let sort = self.note_axis();
            let axis_width = if narrow { 100. } else { 118. };
            let datum: Element<'static, Message> = match sort {
                SortBy::Number => self.note_number(id, number, axis_width),
                SortBy::Title => text(initial(m)).size(20).color(accent).into(),
                _ => {
                    let stamp = axis_time(m, sort);
                    let date_and_time = column![
                        text(cinema::calendar_day(stamp.date())).size(15),
                        text(stamp.format("%H:%M").to_string())
                            .size(12)
                            .color(muted)
                    ]
                    .spacing(3)
                    .align_x(iced::Alignment::End);
                    crate::ui::tooltip::hint(
                        date_and_time,
                        format!("{sort} · {}", stamp.format("%d.%m.%Y %H:%M")),
                        iced::widget::tooltip::Position::Top,
                    )
                    .into()
                }
            };
            let gap = if narrow { 12. } else { 16. };
            let body_width = width - axis_width - Self::RAIL_WIDTH - 2. * gap;
            let badge = if narrow { 118. } else { 146. };
            let show_date = sort != SortBy::DreamDate;
            let show_number = sort != SortBy::Number;
            let available = body_width
                - image_width
                - badge
                - 54.
                - 12.
                - 3. * gap
                - if show_date { 76. + gap } else { 0. }
                - if show_number { 60. + gap } else { 0. };
            let preview = card
                .description
                .plain_preview(160)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let mut info = column![self.catalog_name(title, available, 15.)]
                .spacing(5)
                .width(available);
            if !preview.is_empty() {
                info = info.push(self.catalog_text(&preview, available, 12., muted));
            }
            let mut line = row![
                picture,
                info,
                container(self.note_collection(m, badge)).align_right(badge)
            ]
            .spacing(gap)
            .align_y(Center)
            .height(height - 1.);
            if show_date {
                line = line.push(container(date).align_right(76));
            }
            line = line.push(container(media).align_right(54));
            if show_number {
                line = line.push(self.note_number(id, number, 60.));
            }
            let mut content = column![line].width(body_width);
            if index + 1 < count {
                content = content.push(container(Space::new()).width(Fill).height(1).style(
                    |theme| container::Style {
                        background: Some(tokens::panel(theme).border.color.into()),
                        ..Default::default()
                    },
                ));
            }
            row![
                container(datum).align_right(axis_width),
                Self::timeline_rail(index == 0, index + 1 == count, accent, None),
                content
            ]
            .spacing(gap)
            .align_y(Center)
            .height(height)
            .into()
        };
        let mut layers = stack![container(body).width(width).height(height)];
        if compact {
            layers = layers.push(
                container(Space::new())
                    .width(Fill)
                    .height(Fill)
                    .style(tokens::card_frame),
            );
        }
        if focused || hover > 0. {
            layers = layers.push(Self::tile_accent(
                if focused { 1. } else { hover * 0.65 },
                if focused { 2. } else { 1. },
            ));
        }
        container(layers)
            .style(move |theme: &iced::Theme| container::Style {
                background: compact.then(|| tokens::surface(theme).into()),
                border: iced::Border::default().rounded(tokens::RADIUS),
                ..Default::default()
            })
            .into()
    }
}

fn glyph(icon: Icon, color: Color) -> iced::widget::Svg<'static> {
    icon.view()
        .width(13)
        .height(13)
        .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
}

fn initial(m: &CardManifest) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    crate::domain::model::name_key(m.title.as_deref().unwrap_or_default())
        .graphemes(true)
        .next()
        .unwrap_or("—")
        .to_uppercase()
}

fn axis_time(m: &CardManifest, sort: SortBy) -> chrono::NaiveDateTime {
    match sort {
        SortBy::Created => m.created_at.with_timezone(&chrono::Local).naive_local(),
        SortBy::Updated => m.updated_at.with_timezone(&chrono::Local).naive_local(),
        _ => m.dream_at.naive_local(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_grid_tracks_columns_row_height_and_group_gutter() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.size.width = 1120.;
        shell.notes_view = ViewMode::Compact;
        let grid = shell.catalog_grid(tokens::PAGE_PADDING);
        assert_eq!((grid.columns, grid.height, grid.stride), (3, 118., 132.));
        assert_eq!(3. * grid.width + 2. * grid.gap, 1048.);
        shell.grouped = true;
        let grid = shell.catalog_grid(tokens::PAGE_PADDING);
        assert_eq!(grid.columns, 2);
        assert_eq!(2. * grid.width + grid.gap, 992.);
        shell.notes_view = ViewMode::List;
        let grid = shell.catalog_grid(tokens::PAGE_PADDING);
        assert_eq!(
            (grid.columns, grid.width, grid.height, grid.stride),
            (1, 992., 76., 76.)
        );
    }

    #[test]
    fn note_axis_matches_the_effective_sort_even_when_grouped() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.notes_view = ViewMode::List;
        for sort in SortBy::ALL {
            shell.nav.list.sort = sort;
            shell.grouped = false;
            assert_eq!(shell.note_axis(), sort);
            shell.grouped = true;
            assert_eq!(shell.note_axis(), SortBy::DreamDate);
        }
        let m = &mut shell.cards[0].manifest;
        m.title = Some(" ёж".to_owned());
        assert_eq!(initial(m), "Ё");
        m.title = None;
        assert_eq!(initial(m), "—");
        m.updated_at = m.created_at + chrono::Duration::days(3);
        assert_eq!(axis_time(m, SortBy::DreamDate), m.dream_at.naive_local());
        assert_eq!(
            axis_time(m, SortBy::Created),
            m.created_at.with_timezone(&chrono::Local).naive_local()
        );
        assert_eq!(
            axis_time(m, SortBy::Updated),
            m.updated_at.with_timezone(&chrono::Local).naive_local()
        );
    }

    #[test]
    fn grouped_keyboard_order_follows_the_first_displayed_occurrence() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.grouped = true;
        shell.nav.list.sort = SortBy::Title;
        let mut seen = std::collections::HashSet::new();
        let expected: Vec<_> = shell
            .catalog_groups()
            .into_iter()
            .flat_map(|(_, _, cards)| cards)
            .map(|card| card.manifest.id)
            .filter(|id| seen.insert(*id))
            .collect();
        assert!(!expected.is_empty());
        for mode in ViewMode::ALL {
            shell.notes_view = mode;
            let actual: Vec<_> = shell
                .targets()
                .into_iter()
                .filter_map(|f| match f {
                    Focus::Card(id) => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(actual, expected);
        }
    }
}
