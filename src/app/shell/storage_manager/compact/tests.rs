use super::*;
use crate::{
    app::shell::visual_tests::render,
    domain::model::{DraftCard, Media, MediaKind},
    storage::library::Library,
};

#[test]
#[ignore = "generate the compact wizard's offscreen visual fixtures"]
fn render_compact_wizard() {
    let root = tempfile::tempdir().unwrap();
    let mut lib = Library::create_for_ui(root.path()).unwrap();
    let bytes = include_bytes!("../../../../../assets/cinema/backgrounds/orbit.png");
    let mut draft = DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
    let id = MediaId::new();
    draft.title = Some("Орбита".into());
    draft.cover = Some(id);
    draft.media.push(Media {
        id,
        path: format!("media/{id}.png"),
        original_name: "Орбита.png".into(),
        kind: MediaKind::Photo,
        width: 540,
        height: 810,
        duration_ms: None,
    });
    lib.save_new(&draft, &[], &HashMap::from([(id, bytes.to_vec())]))
        .unwrap();
    let cancel = AtomicBool::new(false);
    let inv = Arc::new(Inventory::scan(lib.root(), &cancel).unwrap());
    let mut shell = Shell::with_demo(true);
    shell.nav.page = Page::List;
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    shell.size = Size::new(1280., 850.);
    let start = Instant::now();
    shell.storage.wizard = Some(Wizard {
        busy: Some(OPENING),
        style: ReviewStyle::Scan,
        started: Some(start),
        ..Default::default()
    });
    let _ = shell.update_wizard(Event::Loaded(Ok(inv.clone())));
    let opening = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(opening.busy, Some(OPENING));
    assert_eq!(opening.started, Some(start));
    assert_eq!(opening.style, ReviewStyle::Scan);
    render(&shell, "compact-opening");
    let _ = shell.update_wizard(Event::Preview(Ok(Arc::new(Sample {
        before: picture(bytes).unwrap(),
        after: None,
        rejected_bytes: None,
    }))));
    let ready = shell.storage.wizard.as_ref().unwrap();
    assert!(ready.busy.is_none() && ready.started.is_none());
    let reveal = ready.reveal.unwrap();
    let _ = shell.update_wizard(Event::Click(Click::Example));
    assert_eq!(shell.storage.wizard.as_ref().unwrap().reveal, Some(reveal));
    assert_eq!(shell.storage.wizard.as_ref().unwrap().busy, Some(PREVIEW));
    shell.storage.wizard = Some(Wizard {
        inv: Some(inv.clone()),
        cut: 50,
        name: "DreamList — копия".into(),
        sample: Some(Arc::new(Sample {
            before: picture(bytes).unwrap(),
            after: None,
            rejected_bytes: None,
        })),
        ..Default::default()
    });
    render(&shell, "compact-original");
    let _ = shell.update_wizard(Event::Choice(0, limit::CUSTOM));
    let _ = shell.update_wizard(Event::CustomLimit("92,50".into()));
    for size in [Size::new(1280., 850.), Shell::MIN_WINDOW_SIZE] {
        shell.size = size;
        let b = render(&shell, "compact-custom");
        assert!(
            b.0["compact-content"].height <= b.0["compact-page"].height,
            "profile overflows at {size:?}: {:?} vs {:?}",
            b.0["compact-content"],
            b.0["compact-page"]
        );
    }
    shell.size = Size::new(1280., 850.);
    let _ = shell.update_wizard(Event::Choice(0, 0));
    let w = shell.storage.wizard.as_mut().unwrap();
    w.busy = Some(PREVIEW);
    w.displayed = Some((0, 0, 0));
    w.started = Some(Instant::now());
    render(&shell, "compact-next");
    let w = shell.storage.wizard.as_mut().unwrap();
    w.busy = Some(CHECK);
    for (style, name) in [
        (ReviewStyle::Cascade, "compact-wait"),
        (ReviewStyle::Scan, "compact-scan"),
        (ReviewStyle::Assemble, "compact-assemble"),
    ] {
        shell.storage.wizard.as_mut().unwrap().style = style;
        render(&shell, name);
    }
    shell.storage.wizard.as_mut().unwrap().busy = None;
    let w = shell.storage.wizard.as_mut().unwrap();
    w.profiles = PRESETS[3];
    w.limit = 3;
    let store::Encoding::Smaller(after) = store::encode(bytes, 0, w.profiles[0]).unwrap() else {
        panic!()
    };
    w.sample = Some(Arc::new(Sample {
        before: picture(bytes).unwrap(),
        after: Some(picture(&after.bytes).unwrap()),
        rejected_bytes: None,
    }));
    render(&shell, "compact-compare");
    let _ = shell.update_wizard(Event::Click(Click::Keep(0)));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert!(w.keep.contains(&0));
    assert_eq!(w.sizes(&inv), inv.sizes);
    render(&shell, "compact-keep");
    let _ = shell.update_wizard(Event::Click(Click::Keep(0)));
    assert!(shell.storage.wizard.as_ref().unwrap().keep.is_empty());
    let w = shell.storage.wizard.as_mut().unwrap();
    w.step = 1;
    w.plan = Some(Arc::new(Plan::prepare(&inv, w.profiles, &cancel).unwrap()));
    let hint = w.hint().unwrap();
    shell.settings_toast(hint.to_owned());
    let with_hint = render(&shell, "compact-check");
    let toast = with_hint.0["compact-toast"];
    let footer = with_hint.0["compact-footer"];
    assert!(toast.height <= 36. && toast.y >= footer.y);
    assert!(toast.y + toast.height <= footer.y + footer.height);
    shell.settings_notice = None;
    let after = render(&shell, "compact-check-dismissed");
    assert_eq!(after.0["compact-footer"], footer);
    assert!(!after.0.contains_key("compact-toast"));
    let _ = shell.update_wizard(Event::Click(Click::Details));
    render(&shell, "compact-exceptions");
    let _ = shell.update_wizard(Event::Click(Click::Details));
    shell.storage.wizard.as_mut().unwrap().step = 2;
    render(&shell, "compact-copy");
    let w = shell.storage.wizard.as_mut().unwrap();
    let sample_path = PathBuf::from("/Volumes/Media/DreamList");
    Arc::make_mut(w.inv.as_mut().unwrap()).root = sample_path.clone();
    w.folder = Some(sample_path.clone());
    w.dest = Some((sample_path, 2_000_000_000));
    render(&shell, "compact-replace");
    shell.size = Shell::MIN_WINDOW_SIZE;
    render(&shell, "compact-replace");
    let w = shell.storage.wizard.as_mut().unwrap();
    w.inv = Some(inv.clone());
    w.folder = None;
    w.dest = None;
    shell.light_theme = true;
    shell.size = Size::new(900., 640.);
    for (i, s) in ["compact-compare", "compact-check", "compact-copy"]
        .iter()
        .enumerate()
    {
        shell.storage.wizard.as_mut().unwrap().step = i;
        render(&shell, s);
    }
}

#[test]
fn minimum_window_keeps_compact_actions_visible() {
    use iced::advanced::{
        Layout,
        layout::Limits,
        widget::{Id, Operation, Tree},
    };
    struct Actions(Vec<(String, iced::Rectangle)>);
    impl Operation for Actions {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self)
        }
        fn text(&mut self, _: Option<&Id>, bounds: iced::Rectangle, label: &str) {
            self.0.push((label.to_owned(), bounds));
        }
    }
    let mut shell = Shell::with_demo(true);
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));

    shell.size = Shell::MIN_WINDOW_SIZE;
    let mut w = Wizard {
        inv: Some(Arc::new(Inventory::default())),
        ..Default::default()
    };
    for (i, label) in [
        "Проверить",
        "К размещению",
        "Создать копию",
        "Заменить библиотеку",
    ]
    .iter()
    .enumerate()
    {
        w.step = i.min(2);
        if i == 3 {
            let path = w.inv.as_ref().unwrap().root.clone();
            w.folder = Some(path.clone());
            w.dest = Some((path, 2_000_000_000));
        }
        let mut element = shell.wizard_view(&w);
        let mut tree = Tree::new(element.as_widget());
        let widget = element.as_widget_mut();
        let node = widget.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, shell.size));
        let mut actions = Actions(Vec::new());
        widget.operate(&mut tree, Layout::new(&node), &renderer, &mut actions);
        let (_, rect) = actions
            .0
            .iter()
            .find(|(s, _)| s == label)
            .expect("primary action");
        assert!(
            rect.height >= 12.
                && rect.y + rect.height <= shell.size.height - 24.
                && rect.x + rect.width <= shell.size.width - 24.,
            "{label} is clipped: {rect:?}"
        );
    }
}

#[test]
fn wizard_defaults_preserve_quality_and_ignore_stale_validation() {
    let mut shell = Shell::with_demo(false);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    let mut w = Wizard::default();
    assert_eq!((w.step, w.profiles, w.limit), (0, [0, 0], 0));
    assert!(!w.allowed(2));
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(tmp.path()).unwrap();
    let inv = Arc::new(Inventory::scan(lib.root(), &w.cancel).unwrap());
    w.inv = Some(inv.clone());
    shell.storage.wizard = Some(w);
    let _ = shell.update(Message::Save);
    assert_eq!(shell.nav.dialog, Some(Dialog::Storage));
    let _ = shell.update_wizard(Event::Click(Click::Example));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!((w.profiles, w.limit), ([2, 2], 3));
    let _ = shell.update_wizard(Event::Click(Click::Reset));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!((w.profiles, w.limit), ([0, 0], 0));
    let plan = Arc::new(Plan::prepare(&inv, w.profiles, &w.cancel).unwrap());
    let _ = shell.update_wizard(Event::Prepared(Ok(plan)));
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(w.step, 2);
    let _ = shell.update_wizard(Event::Folder(Some(tmp.path().into())));
    let old = shell.storage.wizard.as_ref().unwrap().version;
    let _ = shell.update_wizard(Event::Name("Копия".into()));
    let _ = shell.update_wizard(Event::Name("Копия 2".into()));
    assert_eq!(
        shell.storage.wizard.as_ref().unwrap().checking_location,
        Some(old)
    );
    let _ = shell.update_wizard(Event::Location(old, Ok((tmp.path().into(), 1_000_000))));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert!(!w.can_create());
    assert_eq!(w.checking_location, Some(w.version));
    let _ = shell.update_wizard(Event::Location(w.version, Err("Уже существует".into())));
    let _ = shell.update_wizard(Event::Click(Click::Folder));
    let _ = shell.update_wizard(Event::Folder(None));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(w.error.as_deref(), Some("Уже существует"));
    assert!(!w.can_create());
    let _ = shell.update_wizard(Event::Click(Click::Close));
    assert!(!shell.storage.copying());
}

#[test]
fn activity_schedules_only_visible_motion_and_emits_no_app_messages() {
    use super::activity::{Activity, Kind};
    use iced::advanced::{Layout, layout::Limits, widget::Tree};
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let now = Instant::now();
    for kind in [Kind::Connector, Kind::Ring].into_iter().chain(
        [
            ReviewStyle::Cascade,
            ReviewStyle::Scan,
            ReviewStyle::Assemble,
        ]
        .into_iter()
        .map(Kind::Review),
    ) {
        for (animate, visible) in [(true, true), (true, false), (false, true)] {
            let mut element = Activity {
                kind,
                animate,
                started: now,
                color: iced::Color::WHITE,
            }
            .element();
            let mut tree = Tree::new(element.as_widget());
            let widget = element.as_widget_mut();
            let bounds = Size::new(500., 200.);
            let node = widget.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, bounds));
            let mut viewport = iced::Rectangle::with_size(bounds);
            if !visible {
                viewport.y = 250.
            }
            let mut messages = Vec::new();
            let mut shell = iced::advanced::Shell::new(&mut messages);
            let idle = shell.redraw_request();
            widget.update(
                &mut tree,
                &iced::Event::Window(iced::window::Event::RedrawRequested(now)),
                Layout::new(&node),
                iced::mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &viewport,
            );
            let expected = if animate && visible {
                iced::window::RedrawRequest::At(now + crate::ui::effects::FRAME_INTERVAL)
            } else {
                idle
            };
            assert_eq!(shell.redraw_request(), expected);
            assert!(messages.is_empty());
        }
    }
}

#[test]
fn wizard_reveal_starts_on_arrival_only() {
    let mut shell = Shell::with_demo(true);
    shell.storage.wizard = Some(Wizard {
        busy: Some(OPENING),
        ..Default::default()
    });
    let inv = Arc::new(Inventory::default());
    let _ = shell.update_wizard(Event::Loaded(Ok(inv.clone())));
    let phase = |s: &Shell| s.storage.wizard.as_ref().unwrap().reveal.unwrap();
    let profile = phase(&shell);
    let _ = shell.update_wizard(Event::Click(Click::Step(1)));
    assert_eq!(phase(&shell), profile);
    let plan = Plan::prepare(&inv, [0, 0], &AtomicBool::new(false)).unwrap();
    let _ = shell.update_wizard(Event::Prepared(Ok(Arc::new(plan))));
    let checked = phase(&shell);
    assert!(checked > profile);
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    let copy = phase(&shell);
    assert!(copy > checked);
    let _ = shell.update_wizard(Event::Name("Копия".into()));
    assert_eq!(phase(&shell), copy);
    let _ = shell.update_wizard(Event::Click(Click::Step(1)));
    assert!(phase(&shell) > copy);
}

#[test]
fn wizard_toasts_and_popups_do_not_start_a_check() {
    let mut shell = open_test_wizard();
    let inv = Arc::new(Inventory::default());
    let _ = shell.update_wizard(Event::Loaded(Ok(inv.clone())));
    assert!(shell.settings_notice.is_some());
    let w = shell.storage.wizard.as_ref().unwrap();
    let plan = Plan::prepare(&inv, [0, 0], &w.cancel).unwrap();
    let _ = shell.update_wizard(Event::Prepared(Ok(Arc::new(plan))));
    assert!(shell.settings_notice.is_some());
    let _ = shell.update_wizard(Event::Click(Click::Details));
    assert!(shell.settings_notice.is_none());
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    assert_eq!(shell.storage.wizard.as_ref().unwrap().step, 1);
    let _ = shell.dismiss_storage();
    assert!(shell.inspecting());
    let end = shell.pending_motion.as_ref().unwrap().end;
    let _ = shell.update(Message::Tick(end));
    assert!(!shell.inspecting());
    assert!(shell.storage.copying());
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    assert!(shell.settings_notice.is_some());
}

#[test]
#[ignore = "render inspector with anonymous sample notes and covers"]
fn render_inspector() {
    use crate::storage::{
        cinema::Title,
        media_quality::{self, Decision, Mode},
        transaction::hash,
    };
    let tmp = tempfile::tempdir().unwrap();
    let mut lib = Library::create_for_ui(tmp.path()).unwrap();
    let mut draft = DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
    let mut media = HashMap::new();
    let mut policies = BTreeMap::new();
    for (idx, (file, label)) in [
        ("city", "Пейзаж"),
        ("orbit", "Планета"),
        ("lighthouse", "Маяк"),
        ("tide", "Побережье"),
    ]
    .iter()
    .enumerate()
    {
        let id = MediaId::new();
        let bytes = std::fs::read(format!("assets/cinema/backgrounds/{file}.png")).unwrap();
        draft.media.push(Media {
            id,
            path: format!("media/{id}.png"),
            original_name: label.to_string(),
            kind: MediaKind::Photo,
            width: 540,
            height: 810,
            duration_ms: None,
        });
        if idx % 2 == 1 {
            policies.insert(
                id,
                Decision {
                    hash: hash(&bytes),
                    mode: if idx == 1 {
                        Mode::Original
                    } else {
                        Mode::Ineligible
                    },
                },
            );
        }
        media.insert(id, bytes);
    }
    lib.save_new(&draft, &[], &media).unwrap();
    std::fs::write(
        lib.root().join(media_quality::STORE),
        serde_json::to_vec(&BTreeMap::from([(draft.id, policies)])).unwrap(),
    )
    .unwrap();
    for (file, label) in [("ether", "Эфир"), ("tide", "Прилив")] {
        let old = lib.cinema().unwrap();
        let mut next = old.clone();
        let mut t = Title::new("Аниме".into());
        t.name = label.into();
        let id = t.id;
        next.catalog.ids.push(id);
        next.titles.insert(id, t);
        lib.save_cinema(
            &old,
            next,
            Some((
                id,
                std::fs::read(format!("assets/cinema/backgrounds/{file}.png")).unwrap(),
            )),
        )
        .unwrap();
    }
    let cancel = AtomicBool::new(false);
    let inv = Arc::new(Inventory::scan(lib.root(), &cancel).unwrap().for_wizard());
    let plan = Arc::new(Plan::prepare(&inv, PRESETS[3], &cancel).unwrap());
    let mut shell = Shell::with_demo(true);
    shell.nav.page = Page::List;
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    shell.size = Size::new(1280., 850.);
    let id = inv.assets.iter().position(|a| a.label == "Пейзаж").unwrap();
    let cover = inv.assets.iter().position(|a| a.group == 1).unwrap();
    let mut keep = inv.originals.clone();
    keep.extend([id, cover]);
    let (mut panel, _) = inspector::Inspector::open(inv.clone(), plan.clone(), &keep, Some(id));
    panel.current = Some(id);
    panel.sample = Some(Ok(Arc::new(
        inspector::Inspector::sample(&inv, &plan, id, &cancel).unwrap(),
    )));
    for &i in &panel.ids {
        panel.thumbs.insert(
            i,
            Some(scaled_picture(&inv.read(i).unwrap(), 112).unwrap().handle),
        );
    }
    shell.storage.wizard = Some(Wizard {
        step: 1,
        inv: Some(inv.clone()),
        plan: Some(plan.clone()),
        profiles: PRESETS[3],
        limit: 3,
        details: Some(panel),
        keep,
        ..Default::default()
    });
    render(&shell, "compact-inspector");
    shell.light_theme = true;
    shell.size = Shell::MIN_WINDOW_SIZE;
    render(&shell, "compact-inspector-light");
    let panel = shell
        .storage
        .wizard
        .as_mut()
        .unwrap()
        .details
        .as_mut()
        .unwrap();
    let locked = *inv.originals.iter().next().unwrap();
    panel.current = Some(locked);
    panel.sample = Some(Ok(Arc::new(
        inspector::Inspector::sample(&inv, &plan, locked, &cancel).unwrap(),
    )));
    render(&shell, "compact-inspector-locked");
    let _ = shell.update_wizard(Event::Click(Click::Keep(locked)));
    assert!(
        !shell
            .storage
            .wizard
            .as_ref()
            .unwrap()
            .keep
            .contains(&locked)
    );
    render(&shell, "compact-inspector-unlocked");
}

#[test]
fn custom_budget_blocks_invalid_input_but_allows_over_budget_copy() {
    let mut shell = Shell::with_demo(true);
    let mut inventory = Inventory::default();
    inventory.sizes[2] = 92_510_000;
    let inv = Arc::new(inventory);
    let plan = Arc::new(Plan::prepare(&inv, [2, 2], &AtomicBool::new(false)).unwrap());
    shell.storage.wizard = Some(Wizard {
        inv: Some(inv),
        plan: Some(plan.clone()),
        profiles: [2, 2],
        limit: 3,
        ..Default::default()
    });
    let _ = shell.update_wizard(Event::Choice(0, limit::CUSTOM));
    for input in ["", "0", "oops", "-9", "98.002"] {
        let _ = shell.update_wizard(Event::CustomLimit(input.into()));
        let _ = shell.update_wizard(Event::Click(Click::Step(1)));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert_eq!(w.step, 0);
        assert!(!w.allowed(1));
        assert!(
            shell
                .settings_notice
                .as_ref()
                .is_some_and(|(text, _)| text.contains("Укажите лимит"))
        );
    }
    let _ = shell.update_wizard(Event::CustomLimit("92,5".into()));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(w.profiles, [2, 2]);
    assert!(Arc::ptr_eq(w.plan.as_ref().unwrap(), &plan));
    assert!(w.over() && w.busy.is_none());
    assert!(shell.settings_notice.is_none());
    let _ = shell.update_wizard(Event::Click(Click::Step(1)));
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    assert_eq!(shell.storage.wizard.as_ref().unwrap().step, 2);
    let _ = shell.update_wizard(Event::Click(Click::Step(0)));
    let _ = shell.update_wizard(Event::CustomLimit("92.51".into()));
    let _ = shell.update_wizard(Event::Click(Click::Step(1)));
    let _ = shell.update_wizard(Event::Click(Click::Step(2)));
    assert_eq!(shell.storage.wizard.as_ref().unwrap().step, 2);
    let _ = shell.update_wizard(Event::Click(Click::Step(0)));
    let _ = shell.update_wizard(Event::Click(Click::Reset));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(w.limit_bytes(), Some(0));
    assert_eq!(w.profiles, [0, 0]);
}

fn open_test_wizard() -> Shell {
    let mut shell = Shell::with_demo(true);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    shell.reduce = false;
    shell.system_reduce = false;
    shell.storage.wizard = Some(Wizard::default());
    shell
}

#[test]
fn wizard_exits_on_its_own_layer_before_restoring_storage_focus() {
    for close in [
        Message::Dismiss,
        msg(Event::Click(Click::Close)),
        Message::Storage(Control::Wizard(Click::Close).action()),
    ] {
        let mut shell = open_test_wizard();
        let layers = |s: &Shell| {
            crate::ui::effects::scoped(false, || {
                let _view = s.build_view();
                crate::ui::effects::layers()
            })
        };
        assert_eq!(layers(&shell), 3);
        let _ = shell.update(close);
        let end = shell.pending_motion.as_ref().unwrap().end;
        let _ = shell.update(Message::Dismiss);
        assert_eq!(shell.pending_motion.as_ref().unwrap().end, end);
        assert_eq!(layers(&shell), 3);
        let _ = shell.update(Message::Tick(end));
        assert!(!shell.storage.copying());
        assert_eq!(layers(&shell), 2);
        assert_eq!(shell.nav.dialog, Some(Dialog::Storage));
        assert_eq!(shell.focus, Some(Focus::StorageControl(Control::Copy)));
    }
    let mut shell = open_test_wizard();
    shell.reduce = true;
    let _ = shell.update(Message::Dismiss);
    assert!(!shell.storage.copying());
    assert!(shell.pending_motion.is_none());
}

#[test]
fn wizard_cancellation_waits_for_worker_before_exit() {
    let mut shell = open_test_wizard();
    shell.nav.saving = true;
    shell.storage.wizard.as_mut().unwrap().busy = Some(OPENING);
    let _ = shell.update(Message::Dismiss);
    assert!(
        shell
            .storage
            .wizard
            .as_ref()
            .unwrap()
            .cancel
            .load(Ordering::Relaxed)
    );
    assert!(shell.pending_motion.is_none());
    let _ = shell.update(msg(Event::Loaded(Err("Отменено".into()))));
    assert!(shell.storage.copying());
    let end = shell.pending_motion.as_ref().unwrap().end;
    let _ = shell.update(Message::Tick(end));
    assert!(!shell.storage.copying());
    assert!(!shell.nav.saving);
}

#[test]
fn review_rotation_visits_each_style_and_changes_during_long_waits() {
    use activity::Kind;
    let mut styles = ReviewStyles::default();
    let mut last = None;
    for _ in 0..12 {
        let batch = [styles.next(), styles.next(), styles.next()];
        assert!(STYLES.iter().all(|s| batch.contains(s)));
        assert_ne!(last, Some(batch[0]));
        last = Some(batch[2]);
    }
    for initial in STYLES {
        let phases = [0.5, 5.5, 10.5].map(|t| {
            let (Kind::Review(style), opacity) = Kind::Review(initial).phase(t) else {
                unreachable!()
            };
            assert_eq!(opacity, 1.);
            style
        });
        assert_eq!(phases[0], initial);
        assert!(STYLES.iter().all(|s| phases.contains(s)));
    }
}

#[test]
fn cancel_check_returns_to_profile_even_if_result_was_ready() {
    for success in [true, false] {
        let mut shell = open_test_wizard();
        let inv = Arc::new(Inventory::default());
        let w = shell.storage.wizard.as_mut().unwrap();
        w.inv = Some(inv.clone());
        w.profiles = [2, 1];
        w.limit = 3;
        w.busy = Some(CHECK);
        w.started = Some(Instant::now());
        let old_cancel = w.cancel.clone();
        shell.nav.saving = true;
        let _ = shell.update(if success {
            Message::Dismiss
        } else {
            msg(Event::Click(Click::Close))
        });
        assert!(old_cancel.load(Ordering::Relaxed));
        assert!(shell.nav.saving);
        let result = if success {
            Event::Reviewed(
                Arc::new(Plan::prepare(&inv, [2, 1], &AtomicBool::new(false)).unwrap()),
                [None, None],
            )
        } else {
            Event::Prepared(Err("Отменено".into()))
        };
        let _ = shell.update(msg(result));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert!(!shell.nav.saving && shell.pending_motion.is_none());
        assert_eq!(w.step, 0);
        assert_eq!((w.profiles, w.limit), ([2, 1], 3));
        assert!(w.busy.is_none() && w.plan.is_none() && w.error.is_none());
        assert!(w.reveal.is_some() && !w.cancel.load(Ordering::Relaxed));
        let _ = shell.update(msg(Event::Click(Click::Step(1))));
        assert_eq!(shell.storage.wizard.as_ref().unwrap().busy, Some(CHECK));
    }
}

#[test]
fn larger_webp_is_only_measured_and_never_published() {
    use crate::storage::{
        media_quality::{self, Decision, Mode},
        transaction::hash,
    };
    let temp = tempfile::tempdir().unwrap();
    let mut lib = Library::create_for_ui(&temp.path().join("source")).unwrap();
    let mut draft = DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
    let bytes = webp::Encoder::from_rgb(&vec![175; 128 * 128 * 3], 128, 128)
        .encode_lossless()
        .to_vec();
    let mut files = HashMap::new();
    let mut policies = BTreeMap::new();
    for mode in [Mode::Original, Mode::Ineligible] {
        let id = MediaId::new();
        draft.media.push(Media {
            id,
            path: format!("media/{id}.webp"),
            original_name: format!("{mode:?}"),
            kind: MediaKind::Photo,
            width: 128,
            height: 128,
            duration_ms: None,
        });
        files.insert(id, bytes.clone());
        policies.insert(
            id,
            Decision {
                hash: hash(&bytes),
                mode,
            },
        );
    }
    lib.save_new(&draft, &[], &files).unwrap();
    std::fs::write(
        lib.root().join(media_quality::STORE),
        serde_json::to_vec(&BTreeMap::from([(draft.id, policies)])).unwrap(),
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(lib.root(), &cancel).unwrap().for_wizard();
    assert_eq!(inv.assets.len(), 2);
    let plan = Plan::prepare(&inv, [2, 0], &cancel).unwrap();
    for id in 0..2 {
        assert!(!plan.has(id));
        let candidate = plan.rejected_size(id).unwrap();
        assert!(candidate > bytes.len() as u64);
        let sample = inspector::Inspector::sample(&inv, &plan, id, &cancel).unwrap();
        assert!(sample.after.is_none());
        assert_eq!(sample.rejected_bytes, Some(candidate));
    }
    assert_eq!(plan.exception_count(&inv, &inv.originals), 2);
    assert_eq!(plan.exception_count(&inv, &HashSet::new()), 2);
    let dest = store::destination(lib.root(), temp.path(), "result").unwrap();
    store::publish(&inv, &plan, &inv.originals, &dest, 0, &cancel).unwrap();
    for item in &inv.assets {
        assert_eq!(std::fs::read(dest.join(&item.path)).unwrap(), bytes);
    }
}

fn completed_wizard() -> Shell {
    let mut shell = Shell::with_demo(true);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    shell.nav.saving = true;
    let mut inventory = Inventory::default();
    inventory.sizes = [21_350_000, 400_000_000, 10_000_000];
    shell.storage.wizard = Some(Wizard {
        step: 2,
        profiles: [2, 2],
        inv: Some(Arc::new(inventory)),
        busy: Some("Копирование"),
        ..Default::default()
    });
    let _ = shell.update_wizard(Event::Created(Ok((
        "/Volumes/Media/DreamList".into(),
        172_540_000,
    ))));
    shell
}

#[test]
fn completion_uses_verified_bytes_and_releases_previews() {
    let mut shell = completed_wizard();
    assert!(!shell.nav.saving);
    let w = shell.storage.wizard.as_ref().unwrap();
    let result = w.done.as_ref().unwrap();
    assert_eq!(result.original, 431_350_000);
    assert_eq!(result.size, 172_540_000);
    assert!(w.inv.is_none() && w.plan.is_none() && w.sample.is_none());
    assert_eq!(
        w.targets(),
        vec![focus(Click::Close), focus(Click::ShowCopy)]
    );
    let _ = shell.update_wizard(Event::Click(Click::Step(0)));
    let _ = shell.update_wizard(Event::Created(Err("Устаревший ответ".into())));
    let _ = shell.update_wizard(Event::FinderFailed(
        "/tmp/other".into(),
        "Другая копия".into(),
    ));
    let w = shell.storage.wizard.as_ref().unwrap();
    assert_eq!(w.step, 2);
    assert!(w.error.is_none());
    let _ = shell.finish_wizard_close();
    assert!(!shell.storage.copying());
    assert_eq!(shell.nav.dialog, Some(Dialog::Storage));
}

#[test]
#[ignore = "render verified compact copy completion in both themes"]
fn render_compact_completion() {
    let mut shell = completed_wizard();
    shell.size = Shell::MIN_WINDOW_SIZE;
    shell.reduce = true;
    for (light, name) in [(false, "compact-done"), (true, "compact-done-light")] {
        shell.light_theme = light;
        let b = render(&shell, name);
        let content = b.0["compact-result"];
        let footer = b.0["compact-footer"];
        assert!(content.y + content.height <= footer.y);
        assert!(footer.y + footer.height < shell.size.height);
    }
    let w = shell.storage.wizard.as_mut().unwrap();
    w.limit = limit::CUSTOM;
    w.custom_limit = "50".into();
    let _ = render(&shell, "compact-done-limit");
    shell.reduce = false;
    shell.system_reduce = false;
    shell.window_focused = true;
    shell.light_theme = false;
    let mut previous = None;
    for (name, ms) in [
        ("compact-stamp", 360),
        ("compact-flight", 720),
        ("compact-settled", 1750),
    ] {
        let w = shell.storage.wizard.as_mut().unwrap();
        w.limit = 0;
        w.done.as_mut().unwrap().started = Instant::now() - std::time::Duration::from_millis(ms);
        let bounds = render(&shell, name).0;
        let layout = (bounds["compact-result"], bounds["compact-footer"]);
        assert_eq!(*previous.get_or_insert(layout), layout);
    }
}

#[test]
#[cfg(target_os = "macos")]
fn replacement_reconnects_to_the_same_path_and_refreshes_storage() {
    use crate::storage::cinema::Title;
    let dir = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let session = Session::connect(settings.path(), &dir.path().join("live"), true, true).unwrap();
    let shared = session.library.clone();
    let root = session.path.clone();
    let id;
    let mut note = DraftCard::new("2026-12-02T09:00:00+03:00".parse().unwrap());
    let media = MediaId::new();
    note.title = Some("Проверка поиска".into());
    note.media.push(Media {
        id: media,
        path: format!("media/{media}.png"),
        original_name: "Проверка.png".into(),
        kind: MediaKind::Photo,
        width: 540,
        height: 810,
        duration_ms: None,
    });
    {
        let mut lib = shared.lock().unwrap();
        let bytes = include_bytes!("../../../../../assets/cinema/backgrounds/orbit.png");
        lib.save_new(&note, &[], &HashMap::from([(media, bytes.to_vec())]))
            .unwrap();
        let old = lib.cinema().unwrap();
        let mut next = old.clone();
        let mut title = Title::new("Аниме".into());
        title.name = "Проверка".into();
        id = title.id;
        next.catalog.ids.push(id);
        next.titles.insert(id, title);
        lib.save_cinema(
            &old,
            next,
            Some((
                id,
                include_bytes!("../../../../../assets/cinema/backgrounds/orbit.png").to_vec(),
            )),
        )
        .unwrap();
    }
    let mut shell = Shell::with_demo(false);
    shell.settings_dir = Some(settings.path().to_owned());
    shell.loader.state = LoadState::Ready(session);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    let cancel = AtomicBool::new(false);
    let inv = Arc::new(Inventory::scan(&root, &cancel).unwrap().for_wizard());
    let plan = Arc::new(Plan::prepare(&inv, [1, 1], &cancel).unwrap());
    shell.storage.wizard = Some(Wizard {
        step: 2,
        inv: Some(inv.clone()),
        plan: Some(plan.clone()),
        dest: Some((root.clone(), 999_999_999)),
        ..Default::default()
    });
    let _ = shell.update_wizard(Event::Click(Click::Create));
    assert!(!shell.nav.saving);
    assert_eq!(
        shell.storage.wizard.as_ref().unwrap().create_button(),
        Click::Replace
    );
    let w = shell.storage.wizard.as_mut().unwrap();
    w.busy = Some("Замена");
    w.refresh_on_close = true;
    shell.nav.saving = true;
    let result = replace_session(shared.clone(), true, &inv, &plan, &inv.originals, &cancel);
    let _ = shell.update(msg(Event::Replaced(result)));
    let LoadState::Ready(active) = &shell.loader.state else {
        panic!()
    };
    assert_eq!(active.path, root);
    assert!(
        active
            .search_index
            .matches(note.id, &crate::app::search_index::Query::parse("поиска"))
    );
    assert_eq!(active.cards.len(), 1);
    let changed = &shell.cards[0].manifest;
    assert_eq!(changed.id, note.id);
    assert_eq!(changed.media[0].path, format!("media/{media}.webp"));
    assert_eq!(
        shared
            .lock()
            .unwrap()
            .read_card(note.id)
            .unwrap()
            .card()
            .manifest,
        *changed
    );
    assert!(Arc::ptr_eq(&active.library, &shared));
    let path = active.cinema.as_ref().unwrap().cover_path(id).unwrap();
    assert!(path.starts_with(&root) && path.is_file());
    assert!(
        shell
            .cinema
            .optimization_snapshot()
            .titles
            .contains_key(&id)
    );
    assert!(!shell.nav.saving);
    assert_eq!(shell.storage.info.as_ref().unwrap().archives.len(), 1);
    assert!(
        shell
            .storage
            .wizard
            .as_ref()
            .unwrap()
            .done
            .as_ref()
            .unwrap()
            .replaced
    );
}

#[test]
fn failed_replacement_releases_stale_plan_and_preserves_error_after_refresh() {
    let mut shell = Shell::with_demo(true);
    shell.nav.overlay = Some(Overlay::Settings);
    shell.nav.dialog = Some(Dialog::Storage);
    shell.nav.saving = true;
    shell.reduce = true;
    shell.storage.wizard = Some(Wizard {
        step: 2,
        busy: Some("Замена"),
        refresh_on_close: true,
        ..Default::default()
    });
    let _ = shell.update(msg(Event::Preview(Err("Старый ответ".into()))));
    assert!(shell.nav.saving);
    let _ = shell.update(msg(Event::Replaced(Err("Нет места".into()))));
    assert!(!shell.storage.copying());
    let _ = shell.update(Message::Storage(Action::Loaded(Ok(Box::new(Refresh {
        info: StorageInfo {
            library_bytes: 100,
            cinema_bytes: 0,
            preview_bytes: 0,
            archives: vec![],
        },
        warning: None,
    })))));
    assert!(!shell.nav.saving);
    assert!(
        shell
            .storage
            .warning
            .as_deref()
            .unwrap()
            .contains("Нет места")
    );
    assert_eq!(shell.storage.info.as_ref().unwrap().library_bytes, 100);
}

#[test]
fn low_space_keeps_replacement_label_but_disables_publication() {
    let mut inv = Inventory::default();
    inv.root = "/Volumes/Disk/Library".into();
    let mut w = Wizard {
        inv: Some(Arc::new(inv)),
        step: 2,
        folder: Some("/Volumes/Disk/Library".into()),
        error: Some("Недостаточно места".into()),
        ..Default::default()
    };
    assert_eq!(w.create_button(), Click::Replace);
    assert!(!w.can_create());
    w.folder = Some("/Volumes/Disk".into());
    w.name = "Library".into();
    assert_eq!(w.create_button(), Click::Replace);
    assert!(!w.can_create());
    w.name = "Other".into();
    assert_eq!(w.create_button(), Click::Create);
}
