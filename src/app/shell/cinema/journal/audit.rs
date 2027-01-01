//! A check is read-only until a row action or a reviewed batch is applied.
//! The report and selection are kept across frames, never rebuilt on hover.
use super::*;
use crate::storage::cinema::{AuditFix, AuditIssue};
use iced::Alignment::Center;
use iced::widget::column;

const LIST: &str = "cinema-audit-rows";
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Quick,
    Manual,
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Filter(Scope),
    Page(usize),
    Inspect(usize),
    Fix(Uuid, AuditFix),
    Review(Option<AuditFix>),
    Toggle(Uuid),
    ToggleAll,
    Apply,
    Different(Uuid),
}

#[derive(Default)]
struct Preview {
    fixes: BTreeMap<Uuid, AuditFix>,
    rows: std::ops::Range<usize>,
    excluded: BTreeSet<Uuid>,
    page: usize,
}
#[derive(Default)]
pub(super) struct Report {
    issues: Vec<AuditIssue>,
    scope: Scope,
    page: usize,
    detail: Option<usize>,
    duplicates: Vec<Uuid>,
    duplicate_page: usize,
    review: Option<Preview>,
    dismissed: BTreeSet<Uuid>,
    checked: usize,
    quick: usize,
}
impl Report {
    fn needs_refresh(before: &Cinema, after: &Cinema) -> bool {
        before.catalog != after.catalog
            || before.season_numbers != after.season_numbers
            || before.titles.len() != after.titles.len()
            || before
                .titles
                .iter()
                .zip(&after.titles)
                .any(|((id, old), (key, new))| {
                    if id != key {
                        return true;
                    }
                    if old == new {
                        return false;
                    }
                    // A newly compressed poster should not interrupt a review or
                    // discard its exclusions. Any other title edit may affect it.
                    let mut changed = old.clone();
                    changed.cover = new.cover;
                    changed.cover_digest.clone_from(&new.cover_digest);
                    changed != *new
                })
    }
    pub(super) fn new(data: &Cinema) -> Self {
        let mut report = Self::default();
        report.refresh(data);
        report
    }
    pub(super) fn refresh(&mut self, data: &Cinema) {
        self.review = None;
        self.detail = None;
        self.duplicates.clear();
        (self.checked, self.issues) = data.audit_titles(Local::now().date_naive());
        self.issues
            .retain(|i| i.kind != IssueKind::Duplicate || !self.dismissed.contains(&i.id));
        self.issues.sort_by_key(|i| (i.fix.is_none(), i.fix));
        self.quick = self.issues.iter().take_while(|i| i.fix.is_some()).count();
        if self.rows().is_empty() {
            self.scope = Scope::All;
        }
        self.page = self.page.min(self.rows().len().saturating_sub(1) / PAGE);
    }
    pub(super) fn in_detail(&self) -> bool {
        self.review.is_some() || self.detail.is_some()
    }
    pub(super) fn back(&mut self) -> bool {
        self.duplicates.clear();
        self.review.take().is_some() || self.detail.take().is_some()
    }
    fn inspect(&mut self, data: &Cinema, index: usize) {
        let Some(issue) = self.rows().get(index) else {
            return;
        };
        if issue.kind == IssueKind::Duplicate {
            let Some(title) = data.titles.get(&issue.id) else {
                return;
            };
            let key = crate::domain::model::name_key(&title.name);
            let trash: std::collections::HashSet<_> = data.catalog.trash.iter().copied().collect();
            let mut matches = data
                .titles
                .values()
                .filter(|t| !trash.contains(&t.id))
                .filter(|t| t.film == title.film && crate::domain::model::name_key(&t.name) == key)
                .collect::<Vec<_>>();
            matches.sort_by_key(|t| (t.id != title.id, &t.premiere, t.id));
            self.duplicates = matches.into_iter().map(|t| t.id).collect();
            self.duplicate_page = 0;
        }
        self.detail = Some(index);
    }
    fn rows(&self) -> &[AuditIssue] {
        match self.scope {
            Scope::All => &self.issues,
            Scope::Quick => &self.issues[..self.quick],
            Scope::Manual => &self.issues[self.quick..],
        }
    }
    fn duplicate_rows(&self) -> &[Uuid] {
        let start = (self.duplicate_page * PAGE).min(self.duplicates.len());
        &self.duplicates[start..(start + PAGE).min(self.duplicates.len())]
    }
    // Quick corrections are sorted by type. Bound both list and preview work
    // to the current page, even near the end of a very large report.
    fn group(&self, fix: Option<AuditFix>) -> std::ops::Range<usize> {
        let Some(fix) = fix else {
            return 0..self.quick;
        };
        let quick = &self.issues[..self.quick];
        quick.partition_point(|i| i.fix < Some(fix))..quick.partition_point(|i| i.fix <= Some(fix))
    }
}
impl State {
    pub(in crate::app::shell) fn replace_optimized_cinema(&mut self, data: Cinema) {
        // Optimization returns a fresh disk snapshot. Never let a subsequent
        // undo restore stale data over another edit or a move to the trash.
        let undo = self.undo.take().filter(|u| {
            u.audit
                && u.changes.iter().all(|change| {
                    let id = change.title.id;
                    !self.data.catalog.trash.contains(&id)
                        && !data.catalog.trash.contains(&id)
                        && data.titles.contains_key(&id)
                        && self.data.titles.get(&id) == data.titles.get(&id)
                        && self.data.journal.get(&id) == data.journal.get(&id)
                        && self.data.plans.get(&id) == data.plans.get(&id)
                })
        });
        if let Some(panel) = &mut self.panel
            && panel.tab == Tab::Audit
            && Report::needs_refresh(&self.data, &data)
        {
            panel.report.refresh(&data);
        }
        self.replace_data(data);
        self.undo = undo;
    }
}
pub(super) fn top() -> Task<Message> {
    iced::widget::operation::snap_to(
        iced::widget::Id::new(LIST),
        iced::widget::scrollable::RelativeOffset::START,
    )
}
impl Shell {
    pub(super) fn audit_action(&mut self, cmd: Cmd) -> Task<Message> {
        use Cmd::*;
        let c = &mut self.cinema;
        let Some(p) = c.panel.as_mut().filter(|p| p.tab == Tab::Audit) else {
            return Task::none();
        };
        if c.saving || c.current.is_some() {
            return Task::none();
        }
        let r = &mut p.report;
        c.error.clear();
        let fixes: BTreeMap<Uuid, AuditFix> = match cmd {
            Filter(scope) if !r.in_detail() => {
                r.scope = scope;
                r.page = 0;
                return top();
            }
            Page(page) if r.detail.is_none() => {
                if let Some(v) = &mut r.review {
                    v.page = page.min(v.fixes.len().saturating_sub(1) / PAGE)
                } else {
                    r.page = page.min(r.rows().len().saturating_sub(1) / PAGE)
                }
                return top();
            }
            Page(page) if !r.duplicates.is_empty() => {
                r.duplicate_page = page.min((r.duplicates.len() - 1) / PAGE);
                return top();
            }
            Inspect(i) if !r.in_detail() => {
                r.inspect(&c.data, i);
                return top();
            }
            Different(id)
                if r.detail
                    .and_then(|i| r.rows().get(i))
                    .is_some_and(|i| i.kind == IssueKind::Duplicate && i.id == id) =>
            {
                // Dismiss the comparison in this report only. Reopening the audit
                // always checks both titles again.
                r.dismissed.extend(r.duplicates.iter().copied());
                r.refresh(&c.data);
                return top();
            }
            Review(group) if !r.in_detail() && r.scope != Scope::Manual => {
                let rows = r.group(group);
                let fixes: BTreeMap<_, _> = r.issues[rows.clone()]
                    .iter()
                    .filter_map(|i| Some((i.id, i.fix?)))
                    .collect();
                if !fixes.is_empty() {
                    r.review = Some(Preview {
                        fixes,
                        rows,
                        ..Default::default()
                    })
                }
                return top();
            }
            Toggle(id) => {
                if let Some(v) = &mut r.review
                    && v.fixes.contains_key(&id)
                    && !v.excluded.remove(&id)
                {
                    v.excluded.insert(id);
                }
                return Task::none();
            }
            ToggleAll => {
                if let Some(v) = &mut r.review {
                    if v.excluded.is_empty() {
                        v.excluded.extend(v.fixes.keys().copied())
                    } else {
                        v.excluded.clear()
                    }
                }
                return Task::none();
            }
            Fix(id, fix)
                if r.review.is_none()
                    && r.rows().iter().enumerate().any(|(k, i)| {
                        r.detail.is_none_or(|index| k == index) && i.id == id && i.fix == Some(fix)
                    }) =>
            {
                BTreeMap::from([(id, fix)])
            }
            Apply => {
                let Some(v) = &r.review else {
                    return Task::none();
                };
                v.fixes
                    .iter()
                    .filter(|(id, _)| !v.excluded.contains(id))
                    .map(|(&id, &f)| (id, f))
                    .collect()
            }
            _ => return Task::none(),
        };
        if fixes.is_empty() {
            return Task::none();
        }
        if c.data.needs_link_upgrade() {
            return self.cinema_form_error(labels::SNACHALA_OBNOVITE_SVYAZI_V_KINOTEKE);
        }
        let today = Local::now().date_naive();
        if fixes.iter().any(|(id, fix)| {
            c.data.catalog.trash.contains(id)
                || c.data.titles.get(id).and_then(|t| t.audit_fix(today)) != Some(*fix)
        }) {
            r.refresh(&c.data);
            c.error = "Список изменился. Проверьте исправления ещё раз.".into();
            return top();
        }
        if !self.reserve_audit_titles(&fixes.keys().copied().collect::<Vec<_>>()) {
            self.cinema.error =
                "Один из тайтлов сейчас оптимизируется. Повторите после завершения.".into();
            return Task::none();
        }
        let mut next = self.cinema.data.clone();
        let now = chrono::Utc::now();
        for (id, fix) in fixes {
            let t = next.titles.get_mut(&id).unwrap();
            match fix {
                AuditFix::ClearAnnouncement => {
                    if t.status == PLANNED {
                        next.plans.entry(id).or_insert(PlanEntry {
                            added: t.updated,
                            priority: None,
                        });
                    }
                    t.upcoming = false;
                }
                AuditFix::Watching => t.set_viewing_status(WATCHING),
                AuditFix::Watched => t.set_viewing_status(WATCHED),
            }
            t.updated = now;
        }
        self.persist_cinema(next, None, "Исправления сохранены")
    }
}

fn control(
    label: impl Into<String>,
    glyph: Icon,
    cmd: Command,
    accent: bool,
) -> Element<'static, Message> {
    let enabled = !matches!(cmd, Command::Check(Cmd::Apply)) || accent;
    motion(
        MotionFx::Hover,
        button(
            row![glyph.inline(15.), text(label.into()).size(13)]
                .spacing(7)
                .align_y(Center),
        )
        .padding([8, 11])
        .on_press_maybe(enabled.then(|| send(cmd)))
        .style(move |t, s| {
            let mut style = tokens::control(t, s, false, false);
            let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
            if accent {
                style.background =
                    Some(tokens::selected_fill(t, hover, if hover { 0.19 } else { 0.12 }).into());
                style.text_color = t.palette().primary;
            } else if !hover {
                style.background = None;
            }
            style
        }),
    )
}
fn fix_title(t: &Title, fix: AuditFix) -> (&'static str, &'static str, Icon) {
    match (t.upcoming, fix) {
        (_, AuditFix::ClearAnnouncement) => ("Снять анонс", "Без анонса", Icon::Check),
        (false, AuditFix::Watching) => ("В «Смотрю»", "Смотрю", Icon::Play),
        (false, AuditFix::Watched) => ("В «Просмотрено»", "Просмотрено", Icon::Check),
        (true, AuditFix::Watching) => (
            "Снять анонс и отметить «Смотрю»",
            "Без анонса · Смотрю",
            Icon::Play,
        ),
        (true, AuditFix::Watched) => (
            "Снять анонс и отметить «Просмотрено»",
            "Без анонса · Просмотрено",
            Icon::Check,
        ),
    }
}
fn premiere(t: &Title) -> String {
    match t.premiere_date() {
        Some(date) if t.premiere.len() > 4 => day(date, true),
        _ if t.premiere.is_empty() => "Дата неизвестна".into(),
        _ => t.premiere.clone(),
    }
}
fn title_status(t: &Title, fix: AuditFix) -> String {
    match fix {
        AuditFix::ClearAnnouncement => "Анонс".into(),
        _ if t.upcoming => format!("Анонс · {}", STATUSES[t.status]),
        _ => STATUSES[t.status].into(),
    }
}
fn group_name(fix: Option<AuditFix>) -> (&'static str, Icon) {
    match fix {
        Some(AuditFix::ClearAnnouncement) => ("Дата премьеры и анонс", Icon::CalendarCheck),
        Some(AuditFix::Watching) => ("Начат просмотр", Icon::CirclePlay),
        Some(AuditFix::Watched) => ("Все серии просмотрены", Icon::CircleCheck),
        None => ("Проверить вручную", Icon::Pages),
    }
}
fn reason(t: &Title, issue: &AuditIssue) -> String {
    match issue.fix {
        Some(AuditFix::ClearAnnouncement) if t.premiere_due(Local::now().date_naive()) => {
            format!("Премьера · {}", premiere(t))
        }
        Some(AuditFix::Watching | AuditFix::Watched) => format!(
            "{}{} · {} серий",
            if t.upcoming { "Анонс · " } else { "" },
            STATUSES[t.status],
            progress(t)
        ),
        _ => issue.reason.clone(),
    }
}
fn strong(label: impl Into<String>, size: f32) -> Element<'static, Message> {
    text(label.into())
        .size(size)
        .font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..crate::ui::fonts::FAMILY
        })
        .into()
}
fn change(t: &Title, fix: AuditFix, light: bool) -> Element<'static, Message> {
    row![
        hint(title_status(t, fix), light),
        Icon::Next.inline(14.),
        text(fix_title(t, fix).1)
            .size(13)
            .color(tokens::accent(light))
    ]
    .spacing(7)
    .align_y(Center)
    .into()
}
fn pages(page: usize, count: usize) -> Element<'static, Message> {
    let pages = count.div_ceil(PAGE);
    if pages <= 1 {
        return Space::new().into();
    }
    row![
        framed_icon(
            "Предыдущая страница",
            Icon::Earlier,
            page.checked_sub(1)
                .map(|i| send(Command::Check(Cmd::Page(i)))),
            false
        ),
        text(format!("{} / {}", page + 1, pages)).size(13),
        framed_icon(
            "Следующая страница",
            Icon::Next,
            (page + 1 < pages).then(|| send(Command::Check(Cmd::Page(page + 1)))),
            false
        )
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}
impl Shell {
    fn audit_line(
        &self,
        index: usize,
        issue: &AuditIssue,
        preview: Option<&Preview>,
    ) -> Element<'static, Message> {
        let light = self.light_theme;
        let t = &self.cinema.data.titles[&issue.id];
        let cue = reason(t, issue);
        let max = if preview.is_some() { 270. } else { 400. };
        let clip = |s: &str, size| shorten_at(s, max, size).unwrap_or_else(|| s.to_string());
        let caption = row![
            self.poster(t, 32., 44., 6.),
            column![
                strong(clip(&t.name, 14.), 14.),
                hint(clip(&cue, 13.), light)
            ]
            .spacing(3)
            .width(Fill)
        ]
        .align_y(Center)
        .spacing(11);
        if let Some(selection) = preview {
            let on = !selection.excluded.contains(&t.id);
            let check = container(
                on.then(|| {
                    Icon::Check.view().width(14).height(14).style(|theme, _| {
                        iced::widget::svg::Style {
                            color: Some(tokens::surface(theme)),
                        }
                    })
                })
                .map(Element::from)
                .unwrap_or_else(|| Space::new().into()),
            )
            .center(18)
            .style(move |theme| container::Style {
                background: on.then_some(theme.palette().primary.into()),
                border: iced::Border::default().rounded(5).width(1).color(if on {
                    theme.palette().primary
                } else {
                    tokens::muted(light)
                }),
                ..Default::default()
            });
            return button(
                row![check, caption, change(t, selection.fixes[&t.id], light)]
                    .spacing(10)
                    .align_y(Center),
            )
            .padding([11, 12])
            .width(Fill)
            .style(|t, s| rail_style(t, s, false, false))
            .on_press(send(Command::Check(Cmd::Toggle(t.id))))
            .into();
        }
        let action = if let Some(fix) = issue.fix {
            let (label, _, glyph) = fix_title(t, fix);
            control(label, glyph, Command::Check(Cmd::Fix(t.id, fix)), true)
        } else if issue.kind == IssueKind::Duplicate {
            control(
                "Сравнить",
                Icon::CardsView,
                Command::Check(Cmd::Inspect(index)),
                false,
            )
        } else {
            control("Карточка", Icon::Details, Command::Open(t.id), false)
        };
        container(
            row![
                button(caption)
                    .width(Fill)
                    .padding([4, 6])
                    .style(|t, s| {
                        let mut style = rail_style(t, s, false, false);
                        style.text_color = t.palette().text;
                        style
                    })
                    .on_press(send(Command::Check(Cmd::Inspect(index)))),
                action
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding([4, 8])
        .into()
    }
    fn audit_group(
        &self,
        start: usize,
        items: &[AuditIssue],
        count: usize,
    ) -> Element<'static, Message> {
        let fix = items[0].fix;
        let (label, glyph) = group_name(fix);
        let title = row![
            glyph.inline(16.),
            text(label).size(13),
            Space::new().width(Fill),
            fix.filter(|_| count > 1).map(|f| {
                let text = if f == AuditFix::ClearAnnouncement {
                    "Снять анонс у всех"
                } else {
                    "Исправить группу"
                };
                button(
                    row![
                        Icon::DoubleCheck.inline(15.),
                        iced::widget::text(format!("{text} · {count}")).size(13)
                    ]
                    .align_y(Center)
                    .spacing(6),
                )
                .padding([4, 6])
                .on_press(send(Command::Check(Cmd::Review(Some(f)))))
                .style(|t, s| {
                    let mut style = rail_style(t, s, false, false);
                    style.text_color = t.palette().primary;
                    style
                })
            })
        ]
        .align_y(Center)
        .spacing(8);
        let header = container(title)
            .height(38)
            .center_y(38)
            .padding([0, 12])
            .style(|t| {
                container::Style::default()
                    .background(
                        tokens::control(t, button::Status::Active, true, false)
                            .background
                            .unwrap_or(t.palette().background.into()),
                    )
                    .border(iced::border::rounded(iced::border::top(11)))
            });
        let mut group = column![header];
        for (i, issue) in items.iter().enumerate() {
            if i > 0 {
                group = group.push(iced::widget::rule::horizontal(1))
            }
            group = group.push(self.audit_line(start + i, issue, None));
        }
        container(group).padding(1).style(tokens::card_frame).into()
    }
    fn audit_detail(&self, i: &AuditIssue, duplicates: &[Uuid]) -> Element<'static, Message> {
        let data = &self.cinema.data;
        let t = &data.titles[&i.id];
        let light = self.light_theme;
        let mut body = column![
            row![
                self.poster(t, 78., 106., 9.),
                column![
                    strong(&t.name, 18.),
                    text(i.reason.clone()).size(14),
                    status_badge(t.status)
                ]
                .width(Fill)
                .spacing(8)
            ]
            .spacing(14)
            .align_y(Center)
        ]
        .spacing(12);
        if i.kind == IssueKind::Duplicate {
            for other in duplicates.iter().filter_map(|id| data.titles.get(id)) {
                let date = premiere(other);
                body = body.push(
                    container(
                        row![
                            self.poster(other, 32., 44., 6.),
                            column![
                                text(other.name.clone()).size(14),
                                hint(
                                    format!(
                                        "{} · {date} · {}",
                                        other.format_label(),
                                        STATUSES[other.status]
                                    ),
                                    light
                                )
                            ]
                            .width(Fill)
                            .spacing(4),
                            control("Карточка", Icon::Details, Command::Open(other.id), false)
                        ]
                        .spacing(10)
                        .align_y(Center),
                    )
                    .padding(10)
                    .style(tokens::card_frame),
                )
            }
            body = body.push(hint(
                "«Разные тайтлы» скроет совпадение только до следующей проверки.",
                light,
            ));
        } else {
            if !t.premiere.is_empty() {
                body = body.push(hint(format!("Премьера · {}", premiere(t)), light))
            }
            if let Some(fix) = i.fix {
                body = body.push(change(t, fix, light)).push(hint(
                    if t.upcoming {
                        "Убедитесь, что тайтл вышел. Дата премьеры сохранится."
                    } else {
                        "Отметки серий сохранятся."
                    },
                    light,
                ));
            }
        }
        body.into()
    }
    pub(super) fn audit_panel<'a>(&'a self, r: &'a Report) -> Element<'a, Message> {
        let c = &self.cinema;
        let light = self.light_theme;
        if r.issues.is_empty() && c.error.is_empty() {
            return self.audit_success(r.checked);
        }
        let undo = c.undo.as_ref().filter(|u| u.audit);
        let accent = tokens::accent(light);
        let review = r.review.as_ref();
        let emblem = container(
            if review.is_some() {
                Icon::ListChecks
            } else {
                Icon::CircleCheck
            }
            .tinted(20., accent),
        )
        .center(36)
        .style(move |_| {
            container::Style::default()
                .background(accent.scale_alpha(0.12))
                .border(iced::border::rounded(11))
        });
        let header = row![
            emblem,
            strong(
                if review.is_some() {
                    "Проверить изменения"
                } else {
                    "Проверка кинотеки"
                },
                18.
            ),
            Space::new().width(Fill),
            icon("Закрыть", Icon::Close, Command::Close.into())
        ]
        .align_y(Center)
        .spacing(10);
        let mut body = column![].spacing(12);
        let mut fixed = column![].spacing(12);
        let mut footer = row![].spacing(8).align_y(Center);
        if let Some(v) = review {
            let selected = v.fixes.len() - v.excluded.len();
            fixed = fixed.push(
                row![
                    strong(format!("Выбрано {selected} из {}", v.fixes.len()), 15.),
                    Space::new().width(Fill),
                    action(
                        if v.excluded.is_empty() {
                            "Снять выбор"
                        } else {
                            "Выбрать все"
                        },
                        Command::Check(Cmd::ToggleAll),
                        false
                    )
                ]
                .align_y(Center),
            );
            let mut lines = column![];
            for (i, issue) in r.issues[v.rows.clone()]
                .iter()
                .skip(v.page * PAGE)
                .take(PAGE)
                .enumerate()
            {
                if i > 0 {
                    lines = lines.push(iced::widget::rule::horizontal(1))
                }
                lines = lines.push(self.audit_line(i, issue, Some(v)))
            }
            body = body
                .push(container(lines).padding(1).style(tokens::card_frame))
                .push(
                    row![
                        Icon::Info.inline(15.),
                        hint("Даты премьер и отметки серий сохранятся.", light)
                    ]
                    .spacing(7)
                    .align_y(Center),
                );
            footer = footer
                .push(control("Назад", Icon::Earlier, Command::Close, false))
                .push(Space::new().width(Fill))
                .push(pages(v.page, v.fixes.len()))
                .push(Space::new().width(Fill))
                .push(control(
                    format!("Применить · {selected}"),
                    Icon::DoubleCheck,
                    Command::Check(Cmd::Apply),
                    selected > 0,
                ));
        } else if let Some(issue) = r.detail.and_then(|i| r.rows().get(i)) {
            body = body.push(self.audit_detail(issue, r.duplicate_rows()));
            footer = footer
                .push(control("К проверке", Icon::Earlier, Command::Close, false))
                .push(Space::new().width(Fill));
            if issue.kind == IssueKind::Duplicate {
                if r.duplicates.len() > PAGE {
                    footer = footer
                        .push(pages(r.duplicate_page, r.duplicates.len()))
                        .push(Space::new().width(Fill));
                }
                footer = footer.push(control(
                    if r.duplicates.len() > PAGE {
                        format!("Разные тайтлы · {}", r.duplicates.len())
                    } else {
                        "Разные тайтлы".into()
                    },
                    Icon::Check,
                    Command::Check(Cmd::Different(issue.id)),
                    true,
                ));
            } else {
                footer = footer.push(control(
                    "Открыть карточку",
                    Icon::Details,
                    Command::Open(issue.id),
                    false,
                ));
                if let Some(f) = issue.fix {
                    let (label, _, glyph) = fix_title(&c.data.titles[&issue.id], f);
                    footer = footer.push(control(
                        label,
                        glyph,
                        Command::Check(Cmd::Fix(issue.id, f)),
                        true,
                    ));
                }
            }
        } else {
            let items = r.rows();
            if !r.issues.is_empty() {
                let mut tabs = row![].spacing(4);
                for (scope, label, count) in [
                    (Scope::All, "Все", r.issues.len()),
                    (Scope::Quick, "Быстрые", r.quick),
                    (Scope::Manual, "Вручную", r.issues.len() - r.quick),
                ] {
                    let selected = scope == r.scope;
                    tabs = tabs.push(
                        button(
                            text(format!("{label} · {count}"))
                                .size(13)
                                .width(Fill)
                                .center(),
                        )
                        .width(Fill)
                        .padding([8, 10])
                        .on_press(send(Command::Check(Cmd::Filter(scope))))
                        .style(move |t, s| rail_style(t, s, selected, false)),
                    );
                }
                fixed = fixed.push(motion(MotionFx::Rail(r.scope as usize), tabs));
            }
            if items.is_empty() {
                body = body.push(
                    container(
                        column![
                            Icon::CircleCheck.tinted(34., accent),
                            strong(
                                if r.issues.is_empty() {
                                    "Проверка завершена"
                                } else {
                                    "В этой группе замечаний нет"
                                },
                                19.
                            ),
                            hint(format!("Проверено карточек · {}", r.checked), light)
                        ]
                        .align_x(Center)
                        .spacing(10),
                    )
                    .center_x(Fill)
                    .padding(30),
                )
            } else {
                let mut start = r.page * PAGE;
                let end = (start + PAGE).min(items.len());
                while start < end {
                    let fix = items[start].fix;
                    let len = items[start..end]
                        .iter()
                        .take_while(|i| i.fix == fix)
                        .count();
                    let count = fix.map_or(0, |f| r.group(Some(f)).len());
                    body = body.push(self.audit_group(start, &items[start..start + len], count));
                    start += len;
                }
            }
            if let Some(u) = undo {
                footer = footer.push(control(
                    format!("Отменить · {}", u.changes.len()),
                    Icon::Undo,
                    Command::Undo,
                    false,
                ));
            } else if items.len() <= PAGE {
                footer = footer.push(hint(
                    if r.quick > 0 && r.scope != Scope::Manual {
                        "Сначала покажем изменения"
                    } else {
                        "Ручная проверка"
                    },
                    light,
                ));
            }
            footer = footer
                .push(Space::new().width(Fill))
                .push(pages(r.page, items.len()))
                .push(Space::new().width(Fill));
            footer = footer.push(if r.quick > 0 && r.scope != Scope::Manual {
                control(
                    format!("Исправить все · {}", r.quick),
                    Icon::DoubleCheck,
                    Command::Check(Cmd::Review(None)),
                    true,
                )
            } else {
                primary("Готово", Command::Close)
            });
        }
        let area = scrollable(
            container(body)
                .width(Fill)
                .padding(iced::Padding::ZERO.right(10)),
        )
        .height(Fill)
        .id(LIST);
        let mut content = column![
            header,
            iced::widget::rule::horizontal(1),
            fixed,
            motion(
                MotionFx::Slide(format!("audit-{}-{}", r.detail.is_some(), review.is_some())),
                area
            )
        ]
        .spacing(12);
        if !c.error.is_empty() {
            content = content.push(
                text(&c.error)
                    .size(13)
                    .style(|t: &iced::Theme| text::Style {
                        color: Some(t.palette().danger),
                    }),
            )
        }
        let pane = container(content.push(iced::widget::rule::horizontal(1)).push(footer))
            .id("audit-panel")
            .padding(16)
            .width(734)
            .height((self.size.height - 46.).min(if r.in_detail() { 520. } else { 650. }))
            .style(tokens::panel);
        self.backdrop_with(pane.into(), send(Command::Close))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Cmd::*;
    fn fixture() -> Shell {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = crate::app::shell::Page::Cinema;
        shell.size = Size::new(1000., 740.);
        let mut data = Cinema::default();
        for (k, name) in [
            "Орбита тишины",
            "Линия горизонта",
            "Северный ветер",
            "Тихий океан",
            "Тихий океан",
        ]
        .into_iter()
        .enumerate()
        {
            let mut t = Title::new("Фильмы".into());
            t.id = Uuid::from_u128(100 + k as u128);
            t.name = name.into();
            if k < 2 {
                t.upcoming = true;
                t.premiere = format!("2020-12-{}", 18 + 6 * k);
            }
            if k == 2 {
                t.film = false;
                t.category = "Сериалы".into();
                t.episodes = Some(12);
                for n in [1, 2, 4, 5] {
                    assert!(t.toggle_episode(n))
                }
                t.set_viewing_status(PLANNED);
                data.plans.insert(
                    t.id,
                    PlanEntry {
                        priority: Some(Priority::High),
                        added: t.updated,
                    },
                );
            }
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        shell.cinema.replace_data(data);
        let _ = shell.update(send(Command::Audit));
        shell
    }
    fn act(s: &mut Shell, cmd: Cmd) {
        let _ = s.update(send(Command::Check(cmd)));
    }
    fn report(s: &Shell) -> &Report {
        &s.cinema.panel.as_ref().unwrap().report
    }
    #[test]
    fn audit_announcement_preserves_legacy_added_time_and_explicit_priority() {
        let mut s = fixture();
        let [legacy, explicit] = [100, 101].map(Uuid::from_u128);
        let prior = PlanEntry {
            added: s.cinema.data.titles[&explicit].updated - chrono::Duration::days(4),
            priority: Some(Priority::High),
        };
        s.cinema.data.plans.insert(explicit, prior);
        let old = s.cinema.data.titles[&legacy].updated - chrono::Duration::days(9);
        s.cinema.data.titles.get_mut(&legacy).unwrap().updated = old;
        act(&mut s, Review(Some(AuditFix::ClearAnnouncement)));
        act(&mut s, Apply);
        assert_eq!(s.cinema.data.plans[&legacy].added, old);
        assert_eq!(s.cinema.data.plans[&legacy].priority, None);
        assert_eq!(s.cinema.data.plans[&explicit], prior);
        let _ = s.update(send(Command::Undo));
        assert!(!s.cinema.data.plans.contains_key(&legacy));
        assert_eq!(s.cinema.data.titles[&legacy].updated, old);
        assert_eq!(s.cinema.data.plans[&explicit], prior);
    }
    #[test]
    fn audit_undo_and_preview_survive_unrelated_cover_optimization() {
        let mut s = fixture();
        act(&mut s, Review(Some(AuditFix::ClearAnnouncement)));
        act(&mut s, Apply);
        act(&mut s, Review(None));
        act(&mut s, ToggleAll);
        let mut next = s.cinema.data.clone();
        let unrelated = Uuid::from_u128(103);
        let t = next.titles.get_mut(&unrelated).unwrap();
        t.cover = true;
        t.cover_digest = Some("compressed".into());
        s.cinema.replace_optimized_cinema(next);
        assert_eq!(report(&s).review.as_ref().unwrap().excluded.len(), 1);
        assert_eq!(s.cinema.undo.as_ref().unwrap().changes.len(), 2);
        let _ = s.update(send(Command::Close));
        let _ = s.update(send(Command::Undo));
        assert_eq!(report(&s).quick, 3);
        assert_eq!(
            s.cinema.data.titles[&unrelated].cover_digest.as_deref(),
            Some("compressed")
        );
    }
    #[test]
    fn audit_external_edits_to_any_batch_member_invalidate_undo() {
        let id = Uuid::from_u128(101);
        for field in ["title", "plan", "journal", "trash", "deleted"] {
            let mut s = fixture();
            act(&mut s, Review(None));
            act(&mut s, Apply);
            let mut next = s.cinema.data.clone();
            match field {
                "title" => next.titles.get_mut(&id).unwrap().favorite = true,
                "plan" => next.plans.get_mut(&id).unwrap().priority = Some(Priority::High),
                "journal" => next.journal.entry(id).or_default().note = "Заметка".into(),
                "trash" => next.catalog.trash.push(id),
                "deleted" => {
                    next.titles.remove(&id);
                }
                _ => unreachable!(),
            }
            s.cinema.replace_optimized_cinema(next);
            assert!(s.cinema.undo.is_none(), "{field}");
        }
    }
    #[test]
    fn audit_external_deletion_refreshes_cached_comparison() {
        let mut s = fixture();
        act(&mut s, Filter(Scope::Manual));
        act(&mut s, Inspect(0));
        let id = report(&s).duplicates[0];
        let mut next = s.cinema.data.clone();
        next.titles.remove(&id);
        next.catalog.ids.retain(|other| *other != id);
        s.cinema.replace_optimized_cinema(next);
        assert!(!report(&s).in_detail());
        assert!(report(&s).duplicates.is_empty());
        assert!(report(&s).issues.iter().all(|i| i.id != id));
    }
    #[test]
    fn audit_batch_is_one_undo_and_does_not_rewrite_episode_marks() {
        let mut s = fixture();
        let data = s.cinema.data.clone();
        let [a, b, c] = [100, 101, 102].map(Uuid::from_u128);
        assert_eq!(report(&s).quick, 3);
        act(&mut s, Review(None));
        act(&mut s, Toggle(b));
        assert_eq!(s.cinema.data.titles, data.titles);
        act(&mut s, Apply);
        assert_eq!(report(&s).quick, 1);
        assert!(!s.cinema.data.titles[&a].upcoming);
        assert_eq!(s.cinema.data.titles[&a].premiere, data.titles[&a].premiere);
        assert_eq!(s.cinema.data.titles[&b], data.titles[&b]);
        let t = &s.cinema.data.titles[&c];
        assert_eq!(t.status, WATCHING);
        assert!(!t.watched_episode(3) && t.watched_episode(5));
        assert_eq!(s.cinema.data.priority(c), None);
        assert_eq!(s.cinema.data.journal, data.journal);
        let _ = s.update(send(Command::Undo));
        assert_eq!(s.cinema.data.titles, data.titles);
        assert_eq!(s.cinema.data.plans, data.plans);
        assert!(s.cinema.undo.is_none());
        assert_eq!(report(&s).quick, 3);
    }
    #[test]
    fn audit_corrections_reject_stale_preview_and_survive_write_failure() {
        let mut s = fixture();
        act(&mut s, Review(Some(AuditFix::ClearAnnouncement)));
        assert_eq!(report(&s).review.as_ref().unwrap().fixes.len(), 2);
        act(&mut s, ToggleAll);
        act(&mut s, Apply);
        assert!(s.cinema.undo.is_none());
        act(&mut s, ToggleAll);
        s.cinema.saving = true;
        let _ = s.update(msg(Action::Saved(Err("Ошибка записи".into()))));
        assert!(!s.cinema.saving);
        assert!(report(&s).review.is_some());
        let id = Uuid::from_u128(101);
        s.cinema.data.titles.get_mut(&id).unwrap().premiere = "9999".into();
        act(&mut s, Apply);
        assert!(s.cinema.undo.is_none());
        assert!(s.cinema.data.titles[&Uuid::from_u128(100)].upcoming);
        assert!(report(&s).review.is_none());
        assert_eq!(report(&s).quick, 2);
        act(&mut s, Fix(id, AuditFix::ClearAnnouncement));
        assert!(s.cinema.data.titles[&id].upcoming);
        act(
            &mut s,
            Fix(Uuid::from_u128(100), AuditFix::ClearAnnouncement),
        );
        assert_eq!(report(&s).quick, 1);
    }
    #[test]
    fn audit_duplicate_comparison_only_dismisses_for_this_report() {
        let mut s = fixture();
        let before = s.cinema.data.titles.clone();
        act(&mut s, Filter(Scope::Manual));
        let id = report(&s).rows()[0].id;
        act(&mut s, Inspect(0));
        assert!(s.journal_stays_open());
        assert_eq!(report(&s).duplicates.first(), Some(&id));
        assert_eq!(report(&s).duplicates.len(), 2);
        let _ = s.update(send(Command::Close));
        assert!(report(&s).duplicates.is_empty());
        act(&mut s, Inspect(0));
        act(&mut s, Different(id));
        assert!(report(&s).duplicates.is_empty());
        assert!(s.cinema.undo.is_none());
        assert_eq!(s.cinema.data.titles, before);
        assert_eq!(report(&s).issues.len(), 3);
        let _ = s.update(send(Command::Close));
        let _ = s.update(send(Command::Audit));
        assert_eq!(report(&s).issues.len(), 5);
    }

    #[test]
    fn audit_large_groups_bound_comparisons_and_keep_preview_exclusions_across_pages() {
        let mut s = fixture();
        let mut data = s.cinema.data.clone();
        for n in 0..PAGE * 2 {
            let mut t = data.titles[&Uuid::from_u128(100)].clone();
            t.id = Uuid::from_u128(200 + n as u128);
            t.name = "Тихий океан".into();
            data.catalog.ids.push(t.id);
            data.titles.insert(t.id, t);
        }
        data.catalog.trash.push(Uuid::from_u128(200));
        s.cinema.replace_optimized_cinema(data);
        assert_eq!(report(&s).checked, PAGE * 2 + 4);
        act(&mut s, Filter(Scope::Manual));
        act(&mut s, Inspect(0));
        assert_eq!(report(&s).duplicate_rows().len(), PAGE);
        assert_eq!(report(&s).duplicates.len(), PAGE * 2 + 1);
        act(&mut s, Page(usize::MAX));
        assert_eq!(report(&s).duplicate_rows().len(), 1);
        let _ = s.update(send(Command::Close));
        act(&mut s, Filter(Scope::Quick));
        act(&mut s, Review(Some(AuditFix::ClearAnnouncement)));
        let first = report(&s).rows()[0].id;
        act(&mut s, Toggle(first));
        act(&mut s, Page(usize::MAX));
        let v = report(&s).review.as_ref().unwrap();
        assert_eq!(v.page, 2);
        assert_eq!(v.rows.len(), PAGE * 2 + 1);
        assert_eq!(v.rows.len(), v.fixes.len());
        act(&mut s, Apply);
        assert!(s.cinema.data.titles[&first].upcoming);
        assert!(s.cinema.data.titles[&Uuid::from_u128(200)].upcoming);
        assert_eq!(report(&s).quick, 2);
        let _ = s.update(send(Command::Undo));
        assert_eq!(report(&s).quick, PAGE * 2 + 2);
    }
    #[test]
    fn audit_complete_season_and_announcement_get_only_one_quick_action() {
        let mut s = fixture();
        let id = Uuid::from_u128(102);
        let t = s.cinema.data.titles.get_mut(&id).unwrap();
        t.set_series_progress(12, Some(12));
        t.set_viewing_status(PLANNED);
        t.upcoming = true;
        t.premiere = "2020".into();
        let _ = s.update(send(Command::Audit));
        assert_eq!(report(&s).issues.iter().filter(|v| v.id == id).count(), 1);
        act(&mut s, Fix(id, AuditFix::Watched));
        let t = &s.cinema.data.titles[&id];
        assert_eq!(t.status, WATCHED);
        assert_eq!(t.seen, 12);
        assert!(!t.upcoming);
    }
    #[test]
    #[ignore = "offscreen grouped issues, preview and manual comparison"]
    fn render_cinema_audit_combined() {
        use crate::app::shell::visual_tests::render;
        let mut s = fixture();
        for light in [false, true] {
            s.light_theme = light;
            for name in ["list", "preview", "manual"] {
                match name {
                    "preview" => act(&mut s, Review(None)),
                    "manual" => act(&mut s, Inspect(3)),
                    _ => {}
                }
                let bounds = render(&s, &format!("audit-{name}-{light}")).0["audit-panel"];
                assert!(bounds.width <= s.size.width && bounds.height <= s.size.height);
                if report(&s).in_detail() {
                    let _ = s.update(send(Command::Close));
                }
            }
        }
        act(&mut s, Review(None));
        act(&mut s, Apply);
        assert!(s.cinema.undo.is_some());
        assert!(render(&s, "audit-remaining").0.contains_key("audit-panel"));
        let id = report(&s).rows()[0].id;
        act(&mut s, Inspect(0));
        act(&mut s, Different(id));
        assert!(report(&s).issues.is_empty());
        assert_eq!(render(&s, "audit-resolved").0["audit-success"].width, 410.);
        let _ = s.update(send(Command::Close));
        let _ = s.update(send(Command::Undo));
        assert!(s.cinema.data.titles[&Uuid::from_u128(100)].upcoming);
    }
}
