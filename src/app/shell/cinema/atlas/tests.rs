use super::*;
use crate::storage::library::Library;
fn fixture() -> Shell {
    let mut shell = Shell::with_demo(true);
    shell.nav.page = Page::Cinema;
    shell.size = Size::new(1280., 850.);
    shell
}
#[test]
fn cinema_header_returns_directly_from_directory_and_map() {
    let id = Uuid::from_u128(100);
    for animated in [true, false] {
        for map in [true, false] {
            let mut shell = fixture();
            shell.window_focused = true;
            shell.reduce = !animated;
            shell.system_reduce = false;
            shell.cinema.query = "Орбита".into();
            shell.cinema.list_offset = 300.;
            let _ = shell.update(send(Command::Directory));
            if map {
                let _ = shell.update(send(Command::Enter(id)));
                let _ = shell.update(send(Command::Select(id)));
                assert_eq!(shell.cinema.atlas.detail(), Some(id));
            }
            assert!(shell.browsing_universes());
            let click = Message::Navigate(Intent::Page(Page::Cinema));
            let _ = shell.update(if animated {
                Message::Animate(Box::new(click), false)
            } else {
                click
            });
            assert_eq!(shell.nav.page, Page::Cinema);
            assert!(!shell.browsing_universes());
            assert!(shell.pending_motion.is_none());
            assert_eq!(shell.cinema.query, "Орбита");
            assert_eq!(shell.cinema.list_offset, 300.);
            if let Some(slide) = shell.cinema.atlas.slide {
                assert!(!slide.to_atlas);
                let _ = shell.update(send(Command::ModeSettled(slide.start)));
            }
            assert!(shell.cinema.atlas.selection.is_none());
        }
    }
}

#[test]
fn atlas_navigation_and_settings_roundtrip() {
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let links = shell.cinema.data.links().clone();
    let _ = shell.update(msg(Action::Open(id)));
    let _ = shell.update(send(Command::Enter(id)));
    assert_eq!(shell.cinema.atlas.selection, Some(id));
    assert!(shell.cinema.current.is_none());
    let key = shell.cinema.universe().unwrap().key;
    for cmd in [
        Command::Configure(key),
        Command::Rename("Планеты".into()),
        Command::Paint(4),
        Command::Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    assert_eq!(shell.cinema.universe().unwrap().name, "Планеты");
    for cmd in [
        Command::Order(Order::Manual),
        Command::Move(false),
        Command::Zoom(1),
        Command::Scroll(800.),
        Command::Center,
        Command::Fold,
        Command::Chapter(key),
        Command::Cancel,
        Command::Back,
    ] {
        let _ = shell.update(send(cmd));
    }
    assert_eq!(shell.cinema.current, Some(id));
    assert!(!shell.browsing_universes());
    assert_eq!(shell.cinema.data.links(), &links);
    let temp = tempfile::tempdir().unwrap();
    let lib = Library::create(temp.path()).unwrap();
    let initial = lib.cinema().unwrap();
    let mut next = shell.cinema.data.clone();
    let first = Uuid::from_u128(101);
    next.universes.extra.entry(key).or_default().insert(first);
    let _ = lib.save_cinema(&initial, next.clone(), None).unwrap();
    let restored = lib.cinema().unwrap();
    assert_eq!(restored.universes, next.universes);
    assert_eq!(restored.links(), &links);
    assert_eq!(model::index(&restored)[0].ids.len(), 4);
}

#[test]
fn atlas_reuses_nodes_and_handles_cycles() {
    let mut c = State::demo();
    let [a, b, d, e] = [101, 102, 103, 104].map(Uuid::from_u128);
    c.data.join(a, b);
    c.data.join(d, e);
    let keys: Vec<_> = c.data.links().chronologies.iter().map(|ch| ch.id).collect();
    assert_eq!(keys.len(), 3);
    for n in 0..3 {
        c.data
            .catalog
            .links
            .set_crossover(keys[n], keys[(n + 1) % 3], true);
    }
    c.data.universes.extra.entry(keys[0]).or_default().insert(d);
    c.data.catalog.trash.push(a);
    let groups = model::index(&c.data);
    assert_eq!(groups.len(), 1);
    let u = &groups[0];
    assert_eq!(u.ids.len(), 6);
    assert!(!u.ids.contains(&a));
    for order in [Order::Story, Order::Release, Order::Manual] {
        let ids = u.ordered(&c.data, order);
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 6);
        c.atlas.order = order;
        c.atlas.offset = Some(100000.);
        let l = graph::Layout::new(&c, u, 900.);
        assert_eq!(l.offset, l.max);
    }
}

#[test]
#[ignore = "offscreen preview on an isolated library copy"]
fn render_atlas() {
    let Some(path) = std::env::var_os("DREAMLIST_ATLAS_FIXTURE") else {
        return;
    };
    let lib = Library::open_for_ui(std::path::Path::new(&path)).unwrap();
    let mut shell = fixture();
    shell.cinema.replace_data(lib.cinema().unwrap());
    shell.reduce = true;
    let Some(u) = shell
        .cinema
        .universes()
        .iter()
        .find(|u| u.name.starts_with("Звёздные войны"))
    else {
        return;
    };
    let key = u.key;
    let id = u.ids[0];
    let render = super::super::super::visual_tests::render;
    for cmd in [
        Command::Directory,
        Command::Enter(id),
        Command::Menu(Some(Menu::Mode)),
        Command::Menu(Some(Menu::Order)),
        Command::Configure(key),
    ] {
        let name = match cmd {
            Command::Directory => "directory",
            Command::Enter(_) => "map",
            Command::Menu(Some(Menu::Mode)) => "mode",
            Command::Menu(_) => "order",
            _ => "settings",
        };
        let _ = shell.update(send(cmd));
        render(&shell, &format!("atlas-{name}"));
    }
    let _ = shell.update(send(Command::Cancel));
    let marvel = shell
        .cinema
        .universes()
        .iter()
        .find(|u| u.name == "Мстители")
        .map(|u| u.ids[0]);
    if let Some(start) = marvel {
        let _ = shell.update(send(Command::Enter(start)));
        render(&shell, "atlas-avengers");
        let layout = graph::Layout::new(
            &shell.cinema,
            shell.cinema.universe().unwrap(),
            shell.size.width,
        );
        let season = shell
            .cinema
            .universe()
            .unwrap()
            .ids
            .iter()
            .copied()
            .find(|i| layout.seasons(*i).is_some());
        if let Some(season) = season {
            let _ = shell.update(send(Command::Enter(season)));
            render(&shell, "atlas-seasons");
            let _ = shell.update(send(Command::Covers));
            render(&shell, "atlas-posters");
            let _ = shell.update(send(Command::Covers));
        }
        let _ = shell.update(send(Command::Enter(id)));
    }
    shell.light_theme = true;
    shell.size = Shell::MIN_WINDOW_SIZE;
    render(&shell, "atlas-small");
    let layout = graph::Layout::new(
        &shell.cinema,
        shell.cinema.universe().unwrap(),
        shell.size.width,
    );
    if let Some(series) = shell
        .cinema
        .universe()
        .unwrap()
        .ids
        .iter()
        .find_map(|&id| layout.seasons(id).filter(|s| s.len() >= 5))
    {
        let _ = shell.update(send(Command::Select(series[2])));
        render(&shell, "atlas-moons");
        let _ = shell.update(send(Command::Select(id)));
    }
    let _ = shell.update(msg(Action::Open(id)));
    render(&shell, "atlas-card");
}

#[test]
fn back_restores_nested_title_and_rejects_late_map_commands() {
    let mut shell = fixture();
    let [first, second] = [105, 100].map(Uuid::from_u128);
    shell.cinema.list_offset = 3456.;
    for id in [first, second] {
        let _ = shell.update(msg(Action::Open(id)));
    }
    for action in [Command::Enter(second), Command::Back] {
        let _ = shell.update(send(action));
    }
    assert_eq!(shell.cinema.current, Some(second));
    assert_eq!(shell.cinema.trail, vec![first]);
    assert_eq!(shell.cinema.list_offset, 3456.);
    let _ = shell.update(msg(Action::Back));
    assert_eq!(shell.cinema.current, Some(first));
    let _ = shell.update(msg(Action::Close));
    for action in [Command::Fold, Command::Menu(Some(Menu::Order))] {
        let _ = shell.update(send(action));
    }
    assert!(!shell.atlas_popup());
}

#[test]
fn branch_edit_preserves_trashed_titles_and_manual_positions() {
    use Command as Cmd;
    let mut shell = fixture();
    let [first, second, last] = [105, 100, 106].map(Uuid::from_u128);
    let mut data = shell.cinema.data.clone();
    let key = data.links().chronologies[0].id;
    let view = data.universes.views.entry(key).or_default();
    view.order = vec![first, second, last];
    view.branches = vec![
        Branch {
            name: "Общая".into(),
            titles: [first, second, last].into(),
            ..Default::default()
        },
        Branch {
            name: "Скрытая".into(),
            titles: [second].into(),
            ..Default::default()
        },
    ];
    data.catalog.trash.push(second);
    shell.cinema.replace_data(data);
    for action in [
        Cmd::Enter(first),
        Cmd::Configure(key),
        Cmd::Rename("Вместе".into()),
        Cmd::Save,
        Cmd::Order(Order::Manual),
        Cmd::Move(true),
    ] {
        let _ = shell.update(send(action));
    }
    let view = &shell.cinema.data.universes.views[&key];
    assert_eq!(view.order, [last, second, first]);
    assert_eq!(view.branches.len(), 2);
    assert!(view.branches.iter().all(|b| b.titles.contains(&second)));
    assert_eq!(shell.cinema.universe().unwrap().branches.len(), 1);
    let mut data = shell.cinema.data.clone();
    data.catalog.trash.clear();
    shell.cinema.replace_data(data);
    assert_eq!(
        shell.cinema.universe().unwrap().memberships[&second].len(),
        2
    );
}

#[test]
fn legend_reveals_selection_and_last_branch_cannot_disappear() {
    use Command as Cmd;
    let mut shell = fixture();
    let first = Uuid::from_u128(100);
    let key = shell.cinema.data.links().chronologies[0].id;
    for action in [
        Cmd::Enter(first),
        Cmd::Fold,
        Cmd::Chapter(key),
        Cmd::Cancel,
        Cmd::Scroll(2000.),
        Cmd::Highlight(0),
    ] {
        let _ = shell.update(send(action));
    }
    assert!(shell.cinema.atlas.folded.is_empty());
    assert!(shell.cinema.atlas.offset.is_none());
    let n = shell.cinema.universe().unwrap().branches.len();
    let _ = shell.update(send(Cmd::Fold));
    for k in 0..n {
        let _ = shell.update(send(Cmd::Branch(k)));
    }
    assert_eq!(shell.cinema.atlas.hidden.len(), n - 1);
    assert!(!shell.cinema.atlas.error.is_empty());
}

#[test]
fn partial_work_selection_preserves_hidden_seasons_in_merged_profiles() {
    use Command as Cmd;
    let mut shell = fixture();
    let [first, second, last, a, b] = [105, 100, 106, 101, 102].map(Uuid::from_u128);
    let mut data = shell.cinema.data.clone();
    data.join(a, b);
    let keys: Vec<_> = data.links().chronologies.iter().map(|ch| ch.id).collect();
    data.catalog.links.set_crossover(keys[0], keys[1], true);
    for (j, key) in keys.iter().enumerate() {
        let work = data.links().chronologies[j].works[0].id;
        let profile = data.universes.views.entry(*key).or_default();
        profile.scope.insert(*key);
        profile.branches.push(Branch {
            name: format!("Группа {j}"),
            works: [work].into(),
            ..Default::default()
        });
        profile.branches.push(Branch {
            name: format!("Скрытая {j}"),
            titles: [last].into(),
            ..Default::default()
        });
    }
    data.catalog.trash.push(last);
    shell.cinema.replace_data(data);
    let u = shell.cinema.universe_of(first).unwrap();
    let key = u.key;
    let tab = u.memberships[&first][0];
    for action in [
        Cmd::Enter(first),
        Cmd::Configure(key),
        Cmd::Tab(tab),
        Cmd::Title(second),
        Cmd::Save,
    ] {
        let _ = shell.update(send(action));
    }
    let mut data = shell.cinema.data.clone();
    data.catalog.trash.clear();
    shell.cinema.replace_data(data);
    let u = shell.cinema.universe_of(first).unwrap();
    assert_eq!(u.memberships[&last].len(), 3);
    assert!(!u.memberships.contains_key(&second));
    assert!(u.memberships.contains_key(&first));
}

#[test]
fn selected_moon_and_footer_target_the_same_card() {
    let mut shell = fixture();
    let [a, b, d] = [105, 100, 106].map(Uuid::from_u128);
    let _ = shell.update(send(Command::Enter(b)));
    for pick in [b, d, a] {
        let _ = shell.update(send(Command::Select(pick)));
        let c = &shell.cinema;
        assert_eq!(c.atlas.selection, Some(pick));
        let l = graph::Layout::new(c, c.universe().unwrap(), shell.size.width);
        let parts = l.seasons(pick).unwrap();
        let moons = season_chips(c, parts, pick, 5);
        assert_eq!(moons, season_chips(c, parts, pick, 3));
        assert_eq!(moons.len(), 3);
        assert!(moons.iter().any(|(id, _)| *id == pick));
    }
    let _ = shell.update(msg(Action::Open(a)));
    assert_eq!(shell.cinema.current, Some(a));
    for n in 2..=80 {
        for i in 0..n {
            let moons = season_window(n, i, 5);
            assert!(moons.contains(&i));
            assert_eq!(moons.len(), n.min(5));
            assert!(season_window(n, i, 3).all(|j| moons.contains(&j)));
        }
    }
}

#[test]
#[ignore = "Offscreen episode grid"]
fn render_episode_hover() {
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let _ = shell.update(send(Command::Enter(id)));
    let render = super::super::super::visual_tests::render;
    let before = render(&shell, "atlas-rest");
    let after = render(&shell, "atlas-hover");
    let panel = before.0["atlas-inspector"];
    assert!(panel.contains(before.0["atlas-episode-five"].center()));
    assert!((panel.x + panel.width + Inspector::GAP - shell.size.width).abs() < 1.);
    assert_eq!(
        before.0["atlas-episode-five"],
        after.0["atlas-episode-five"]
    );
    let card = before.0["atlas-open-card"];
    let next = before.0["atlas-next-season"];
    assert_eq!(card.center_y(), next.center_y());
    assert!(card.x + card.width < next.x && next.x + next.width < panel.x + panel.width);
    let _ = shell.update(send(Command::Select(Uuid::from_u128(106))));
    let last = render(&shell, "atlas-final-season");
    assert!(!last.0.contains_key("atlas-next-season"));
    assert!(last.0["atlas-open-card"].width > card.width + next.width);
}

#[test]
fn episode_clicks_validate_selection_and_share_the_card_history() {
    let mut shell = fixture();
    let [first, other] = [105, 106].map(Uuid::from_u128);
    let _ = shell.update(send(Command::Enter(other)));
    for action in [
        Command::Mark(first, 3),
        Command::Mark(other, 13),
        Command::Mark(other, 0),
    ] {
        let _ = shell.update(send(action));
    }
    assert_eq!(shell.cinema.data.titles[&first].seen, 12);
    assert_eq!(shell.cinema.data.titles[&other].seen, 0);
    let _ = shell.update(send(Command::Mark(other, 4)));
    let t = &shell.cinema.data.titles[&other];
    assert!(t.watched_episode(4) && !t.watched_episode(1));
    assert_eq!(t.status, WATCHING);
    let _ = shell.update(send(Command::Select(first)));
    let _ = shell.update(msg(Action::Open(first)));
    let _ = shell.update(msg(Action::Status(REWATCHING)));
    let _ = shell.update(send(Command::Enter(first)));
    let _ = shell.update(send(Command::Mark(first, 2)));
    assert_eq!(shell.cinema.data.titles[&first].seen, 12);
    assert!(shell.cinema.replay(first).unwrap().contains(&2));
    let replay = progress::Progress::new(&shell.cinema, &shell.cinema.data.titles[&first]).unwrap();
    assert_eq!(replay.next(), Some(1));
    assert_eq!(replay.summary(), "1 / 12");
    let _ = shell.update(send(Command::Mark(first, 2)));
    assert!(shell.cinema.replay(first).unwrap().is_empty());
    let _ = shell.update(send(Command::Back));
    let _ = shell.update(send(Command::Mark(first, 3)));
    assert!(shell.cinema.replay(first).unwrap().is_empty());
}

#[test]
fn season_labels_follow_the_work_and_refresh_on_edit() {
    let mut c = State::demo();
    let [a, b, d] = [105, 100, 106].map(Uuid::from_u128);
    let original = c.atlas_season(b).unwrap();
    assert_eq!(original.number, 2);
    let reordered = season_chips(&c, &[d, b, a], b, 3);
    assert_eq!(reordered[1], (b, original));
    assert_eq!(season_chips(&c, &[b, d], b, 3)[0], (b, original));
    let mut data = c.data.clone();
    data.season_numbers.insert(
        b,
        crate::storage::cinema::SeasonNumber {
            season: 8.try_into().unwrap(),
            part: Some(2.try_into().unwrap()),
        },
    );
    c.replace_data(data);
    assert_eq!(c.atlas_season(b).unwrap().long(), "Сезон 8, часть 2");
}

#[test]
#[ignore]
fn render_season_focus() {
    let Some(path) = std::env::var_os("DREAMLIST_ATLAS_FIXTURE") else {
        return;
    };
    let lib = Library::open_for_ui(std::path::Path::new(&path)).unwrap();
    let mut shell = fixture();
    shell.cinema.replace_data(lib.cinema().unwrap());
    shell.reduce = true;
    let Some(u) = shell
        .cinema
        .universes()
        .iter()
        .find(|u| u.name == "Мастера меча онлайн")
    else {
        return;
    };
    let Some(parts) = u
        .chapters
        .iter()
        .flat_map(|ch| &ch.works)
        .map(|(_, _, ids)| ids)
        .max_by_key(|ids| ids.len())
    else {
        return;
    };
    let season = |chip: &str| {
        parts.iter().copied().find(|&id| {
            shell
                .cinema
                .atlas_season(id)
                .is_some_and(|l| l.chip() == chip)
        })
    };
    let (Some(second), first_part, second_part) = (season("2"), season("3¹"), season("3²"))
    else {
        return;
    };
    let render = super::super::super::visual_tests::render;
    let _ = shell.update(send(Command::Enter(second)));
    render(&shell, "atlas-sao");
    let _ = shell.update(send(Command::AllLinks(second)));
    render(&shell, "atlas-sao-all");
    for (id, name) in [(first_part, "first"), (second_part, "second")] {
        if let Some(id) = id {
            let _ = shell.update(send(Command::Select(id)));
            render(&shell, &format!("atlas-sao-{name}"));
        }
    }
    shell.size = Size::new(900., 640.);
    shell.light_theme = true;
    let _ = shell.update(send(Command::Select(second)));
    render(&shell, "atlas-sao-small");
}

#[test]
fn season_overview_is_local_and_rejects_a_stale_toggle() {
    let mut shell = fixture();
    let [first, second] = [105, 100].map(Uuid::from_u128);
    let _ = shell.update(send(Command::Enter(first)));
    let _ = shell.update(send(Command::AllLinks(first)));
    assert!(shell.cinema.atlas.all_links);
    assert_eq!(shell.cinema.atlas.selection, Some(first));
    let _ = shell.update(send(Command::Select(second)));
    assert!(!shell.cinema.atlas.all_links);
    let _ = shell.update(send(Command::AllLinks(first)));
    assert!(!shell.cinema.atlas.all_links);
    for expected in [true, false] {
        let _ = shell.update(send(Command::AllLinks(second)));
        assert_eq!(shell.cinema.atlas.all_links, expected);
        assert_eq!(shell.cinema.atlas.selection, Some(second));
    }
}

#[test]
fn editing_a_temporarily_split_universe_does_not_duplicate_branches_on_rejoin() {
    let mut shell = fixture();
    let mut data = shell.cinema.data.clone();
    let [a, b] = [101, 102].map(Uuid::from_u128);
    data.join(a, b);
    let maps = model::index(&data);
    let (left, right) = (maps[0].key, maps[1].key);
    for (i, u) in maps.iter().enumerate() {
        let p = data.universes.views.entry(u.key).or_default();
        p.scope.insert(u.key);
        p.branches.push(Branch {
            name: format!("Ветка {i}"),
            titles: u.ids.iter().copied().collect(),
            ..Default::default()
        });
    }
    data.catalog.links.set_crossover(left, right, true);
    shell.cinema.replace_data(data);
    let key = shell.cinema.universes()[0].key;
    let id = maps.iter().find(|u| u.key == key).unwrap().ids[0];
    for cmd in [Command::Enter(id), Command::Configure(key), Command::Save] {
        let _ = shell.update(send(cmd));
    }
    let mut data = shell.cinema.data.clone();
    data.catalog.links.set_crossover(left, right, false);
    shell.cinema.replace_data(data);
    for cmd in [
        Command::Configure(key),
        Command::Name("Новая".into()),
        Command::Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    let mut data = shell.cinema.data.clone();
    data.catalog.links.set_crossover(left, right, true);
    let reunited = model::index(&data);
    assert_eq!(reunited[0].branches.len(), 2);
    assert!(reunited[0].branches.iter().any(|b| b.name == "Новая"));
}

#[test]
fn series_flight_is_only_for_selecting_a_new_sphere() {
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let [a, b] = [105, 100].map(Uuid::from_u128);
    let _ = shell.update(send(Command::Directory));
    let _ = shell.update(send(Command::Enter(a)));
    let expand = Command::ExpandSeries(a, iced::Point::new(100., 150.), 48.);
    let _ = shell.update(send(expand.clone()));
    assert!(shell.cinema.atlas.expansion.is_some());
    let _ = shell.update(send(Command::Select(b)));
    assert!(shell.cinema.atlas.expansion.is_none());
    let _ = shell.update(send(Command::Overview(b)));
    assert!(shell.cinema.atlas.expansion.is_some());
    assert!(shell.cinema.atlas.offset.is_some());
    shell.reduce = true;
    let _ = shell.update(send(expand));
    assert!(shell.cinema.atlas.expansion.is_none());
    let _ = shell.update(send(Command::Overview(a)));
    assert!(shell.cinema.atlas.expansion.is_none());
    let _ = shell.update(send(Command::Catalog));
    assert!(shell.cinema.atlas.slide.is_none());
}

#[test]
fn mode_heading_is_one_click_target_and_fits_the_catalog_drawer() {
    use iced::advanced::{Layout, layout::Limits, widget::Tree};
    use iced::mouse::{Button, Cursor, Event};
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    let mut shell = fixture();
    for (context, label) in [
        (None, "Кинотека"),
        (None, "Вселенные"),
        (Some("Вселенные"), "Квартет попаданцев"),
    ] {
        for (x, y) in [(12., 6.), (14., 27.), (-18., 20.), (22., -3.), (22., 43.)] {
            let mut el = shell.atlas_heading(context, label);
            let mut tree = Tree::new(el.as_widget());
            let node = el.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, shell.size),
            );
            let bounds = node.bounds();
            assert_eq!(bounds.height, 40.);
            assert_eq!(
                node.children()[0].bounds(),
                bounds.expand(tokens::MODE_HEADING_OUTSET)
            );
            let x = if x < 0. { bounds.width + x } else { x };
            let mut messages = Vec::new();
            for event in [
                Event::ButtonPressed(Button::Left),
                Event::ButtonReleased(Button::Left),
            ] {
                el.as_widget_mut().update(
                    &mut tree,
                    &iced::Event::Mouse(event),
                    Layout::new(&node),
                    Cursor::Available(iced::Point::new(x, y)),
                    &renderer,
                    &mut iced::advanced::clipboard::Null,
                    &mut iced::advanced::Shell::new(&mut messages),
                    &bounds.expand(tokens::MODE_HEADING_OUTSET),
                );
            }
            assert_eq!(messages.len(), 1);
            let _ = shell.update(messages.pop().unwrap());
            assert_eq!(shell.cinema.atlas.menu, Some(Menu::Mode));
            let _ = shell.update(send(Command::Cancel));
        }
    }
}

#[test]
#[ignore = "offscreen atlas at minimum and regular window sizes"]
fn render_atlas_directory() {
    let mut shell = fixture();
    shell.reduce = true;
    let mut data = shell.cinema.data.clone();
    for title in data.titles.values_mut() {
        title.cover = true;
    }
    for b in [101, 102, 103, 104] {
        data.join(Uuid::from_u128(100), Uuid::from_u128(b))
    }
    shell.cinema.replace_data(data);
    let _ = shell.update(send(Command::Directory));
    let render = super::super::super::visual_tests::render;
    for (w, h, light) in [
        (900., 640., true),
        (1020., 720., false),
        (1280., 850., false),
    ] {
        shell.light_theme = light;
        shell.size = Size::new(w, h);
        let _ = shell.update(send(Command::Catalog));
        render(&shell, "cinema-mode-heading");
        let _ = shell.update(send(Command::Menu(Some(Menu::Mode))));
        render(&shell, "cinema-mode-open");
        let _ = shell.update(send(Command::Cancel));
        let _ = shell.update(send(Command::Directory));
        let _ = shell.update(send(Command::Scope(SearchScope::Universes)));
        let _ = shell.update(send(Command::Find("Орбита".to_owned())));
        render(&shell, "universe-grid");
        let _ = shell.update(send(Command::Menu(Some(Menu::Scope))));
        render(&shell, "universe-scope");
        let _ = shell.update(send(Command::Cancel));
    }
    let _ = shell.update(send(Command::Enter(Uuid::from_u128(100))));
    shell.size = Shell::MIN_WINDOW_SIZE;
    render(&shell, "universe-minimum");
    shell.cinema.atlas.cache.get_mut().unwrap()[0].name =
        "Квартет попаданцев и другие герои параллельных миров".to_owned();
    let _ = shell.update(send(Command::Select(Uuid::from_u128(100))));
    let _ = shell.update(send(Command::Menu(Some(Menu::Mode))));
    render(&shell, "universe-mode-open");
    let _ = shell.update(send(Command::Cancel));
    render(&shell, "universe-detail");
    let _ = shell.update(send(Command::Overview(Uuid::from_u128(100))));
    render(&shell, "universe-overview");
    shell.size = Size::new(1280., 850.);
    shell.cinema.atlas.cache.get_mut().unwrap()[0].name = "Орбита тишины".to_owned();
    let _ = shell.update(send(Command::Select(Uuid::from_u128(100))));
    render(&shell, "universe-guide");
    shell.size = Shell::MIN_WINDOW_SIZE;
    shell.light_theme = true;
    shell.cinema.atlas.order = Order::Manual;
    let manual = render(&shell, "universe-manual");
    let panel = manual.0["atlas-inspector"];
    assert!(panel.height <= graph::map_height(shell.size.height) - 16.);
    assert!(panel.contains(manual.0["atlas-episode-five"].center()));
    let id = Uuid::from_u128(100);
    let mut data = shell.cinema.data.clone();
    data.titles
        .get_mut(&id)
        .unwrap()
        .set_series_progress(73, Some(120));
    shell.cinema.replace_data(data);
    let _ = shell.update(send(Command::Enter(id)));
    let compact = render(&shell, "atlas-long-small").0["atlas-inspector"];
    shell.size = Size::new(1280., 850.);
    shell.light_theme = false;
    let tall = render(&shell, "atlas-long").0["atlas-inspector"];
    assert!(tall.height > compact.height + 80.);
    assert!(tall.height <= graph::map_height(shell.size.height) - 16.);
    let _ = shell.update(send(Command::Mark(id, 80)));
    assert!(shell.cinema.data.titles[&id].watched_episode(80));
}

#[test]
fn leaving_a_series_for_a_film_animates_the_new_layout() {
    use Command::*;
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let [series, film] = [105, 100].map(Uuid::from_u128);
    let mut data = shell.cinema.data.clone();
    data.titles.get_mut(&film).unwrap().film = true;
    shell.cinema.replace_data(data);
    for action in [Directory, Enter(series), Select(series), Select(film)] {
        let _ = shell.update(send(action));
    }
    let atlas = &shell.cinema.atlas;
    assert_eq!(atlas.detail(), Some(film));
    assert!(atlas.expansion.is_some());
    assert!(atlas.overview_offset.is_none());
}

#[test]
fn overview_pan_only_survives_an_unchanged_layout() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(105);
    let key = shell.cinema.data.links().chronologies[0].id;
    for action in [Directory, Enter(id), Select(id), Overview(id)] {
        let _ = shell.update(send(action));
    }
    assert_eq!(shell.cinema.atlas.offset, Some(0.));
    let _ = shell.update(send(Select(id)));
    shell.size.width -= 200.;
    let _ = shell.update(send(Overview(id)));
    assert!(shell.cinema.atlas.offset.is_none());
    for action in [Select(id), Highlight(0), Overview(id)] {
        let _ = shell.update(send(action));
    }
    assert!(shell.cinema.atlas.offset.is_none());
    for action in [Select(id), Fold, Chapter(key), Cancel] {
        let _ = shell.update(send(action));
    }
    assert!(shell.cinema.atlas.overview_offset.is_none());
    let _ = shell.update(send(Chapter(key)));
    assert!(shell.cinema.atlas.folded.is_empty());
    let _ = shell.update(send(Overview(id)));
    assert!(shell.cinema.atlas.offset.is_none());
}

#[test]
fn background_restores_map_and_keeps_season_navigation_local() {
    use Command::*;
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let [a, b] = [105, 100].map(Uuid::from_u128);
    for action in [Directory, Enter(a)] {
        let _ = shell.update(send(action));
    }
    assert!(shell.cinema.atlas.overview);
    assert!(!shell.cinema.atlas.hide_covers);
    for action in [Covers, Zoom(1), Select(a), Select(b), Overview(a)] {
        let _ = shell.update(send(action));
    }
    assert_eq!(shell.cinema.atlas.detail(), Some(b));
    for action in [
        AllLinks(b),
        Overview(b),
        AllLinks(b),
        EpisodeScroll(
            b,
            progress::Position {
                offset: 10.,
                columns: 6,
                rows: 2,
                anchor: 1,
            },
        ),
    ] {
        let _ = shell.update(send(action));
    }
    let atlas = &shell.cinema.atlas;
    assert!(atlas.overview && !atlas.all_links && atlas.hide_covers);
    assert!(atlas.episode_scroll.is_none());
    assert!(atlas.expansion.is_some());
    assert_eq!(atlas.zoom, 1);
    assert_eq!(atlas.selection, Some(b));
    assert!(shell.cinema.universe().is_some());
    for action in [Back, Enter(b)] {
        let _ = shell.update(send(action));
    }
    assert!(!shell.cinema.atlas.hide_covers);
}

#[test]
fn stale_slide_completion_cannot_close_a_new_universe() {
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let title = Uuid::from_u128(100);
    let _ = shell.update(send(Command::Enter(title)));
    let _ = shell.update(send(Command::Catalog));
    let old = shell.cinema.atlas.slide.unwrap().start;
    assert_eq!(shell.cinema.atlas.selection, Some(title));
    let _ = shell.update(send(Command::Directory));
    let _ = shell.update(send(Command::Enter(title)));
    let _ = shell.update(send(Command::ModeSettled(old)));
    assert!(shell.browsing_universes());
    assert_eq!(shell.cinema.atlas.selection, Some(title));
    let _ = shell.update(send(Command::Catalog));
    let start = shell.cinema.atlas.slide.unwrap().start;
    let _ = shell.update(send(Command::ModeSettled(start)));
    assert!(shell.cinema.atlas.slide.is_none());
    assert!(shell.cinema.atlas.selection.is_none());
}

#[test]
fn directory_search_resets_only_universe_scroll() {
    let mut shell = fixture();
    shell.cinema.list_offset = 547.;
    let _ = shell.update(send(Command::Directory));
    let _ = shell.update(send(Command::DirectoryScroll(690.)));
    let _ = shell.update(send(Command::Find("Орбита".to_owned())));
    assert_eq!(shell.cinema.atlas.directory_offset, 0.);
    assert_eq!(shell.cinema.atlas.query, "Орбита");
    let _ = shell.update(send(Command::DirectoryScroll(270.)));
    let _ = shell.update(send(Command::Menu(Some(Menu::Scope))));
    assert!(shell.atlas_menu_open());
    let _ = shell.update(send(Command::Scope(SearchScope::Titles)));
    assert!(!shell.atlas_menu_open());
    assert_eq!(shell.cinema.atlas.directory_offset, 0.);
    assert_eq!(shell.cinema.atlas.query, "Орбита");
    let _ = shell.update(send(Command::Enter(Uuid::from_u128(100))));
    let _ = shell.update(send(Command::Menu(Some(Menu::Scope))));
    let _ = shell.update(send(Command::Scope(SearchScope::All)));
    assert!(!shell.atlas_menu_open());
    let _ = shell.update(send(Command::Back));
    assert!(shell.atlas_directory());
    assert_eq!(shell.cinema.atlas.scope, SearchScope::Titles);
    assert_eq!(shell.cinema.atlas.query, "Орбита");
    let _ = shell.update(send(Command::Find(String::new())));
    assert!(shell.cinema.atlas.query.is_empty());
    assert_eq!(shell.cinema.atlas.scope, SearchScope::Titles);
    assert_eq!(shell.cinema.list_offset, 547.);
}

#[test]
fn directory_scopes_separate_names_and_keep_chronologies_in_all() {
    use SearchScope::*;
    let mut data = State::demo().data;
    let mut u = model::index(&data).remove(0);
    u.name = "Галактика".into();
    u.chapters[0].name = "Пролог".into();
    data.titles.get_mut(&u.ids[0]).unwrap().name = "Путешествие".into();
    for (needle, universe, title) in [
        ("галактика", true, false),
        ("пролог", false, false),
        ("путешествие", false, true),
        ("", true, true),
    ] {
        assert!(All.matches(&u, &data, needle));
        assert_eq!(Universes.matches(&u, &data, needle), universe);
        assert_eq!(Titles.matches(&u, &data, needle), title);
    }
    assert!(!All.matches(&u, &data, "нет совпадений"));
}

#[test]
#[ignore = "offscreen grouped overview on an isolated library copy"]
fn render_grouped_story() {
    let Some(path) = std::env::var_os("DREAMLIST_ATLAS_FIXTURE") else {
        return;
    };
    let lib = Library::open_for_ui(std::path::Path::new(&path)).unwrap();
    let mut shell = fixture();
    shell.cinema.replace_data(lib.cinema().unwrap());
    shell.reduce = true;
    let render = super::super::super::visual_tests::render;
    for (title, name) in [
        ("Леди Баг", "ladybug"),
        ("My Little Pony", "pony"),
        ("Бен 10", "ben"),
        ("Вакфу", "wakfu"),
        ("Квартет попаданцев", "quartet"),
        ("Мстители", "marvel"),
        ("Мастера меча онлайн", "sao"),
        ("Звёздные войны", "galaxy"),
    ] {
        let Some(id) = shell
            .cinema
            .universes()
            .iter()
            .find(|u| u.name.starts_with(title))
            .map(|u| u.ids[0])
        else {
            continue;
        };
        let _ = shell.update(send(Command::Directory));
        let _ = shell.update(send(Command::Enter(id)));
        for (w, h, light) in [(1280., 850., false), (900., 640., true)] {
            shell.size = Size::new(w, h);
            shell.light_theme = light;
            render(&shell, name);
            if name == "pony" {
                let c = &shell.cinema;
                let l = graph::Layout::new(c, c.universe().unwrap(), w);
                let _ = shell.update(send(Command::Scroll(l.max)));
                render(&shell, "pony-extras");
                shell.cinema.atlas.offset = None;
            }
        }
    }
}

#[test]
fn season_map_redraws_both_ways_and_background_really_dismisses_it() {
    use crate::ui::effects::atlas::EXPAND;
    use iced::advanced::{Layout, Shell as Events, clipboard::Null, layout::Limits, widget::Tree};
    use iced::{
        Event, Rectangle, mouse,
        window::{Event::RedrawRequested, RedrawRequest},
    };
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let a = Uuid::from_u128(105);
    for action in [
        Command::Directory,
        Command::Enter(a),
        Command::ExpandSeries(a, iced::Point::new(180., 225.), 48.),
    ] {
        let _ = shell.update(send(action));
    }
    let renderer = iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
        crate::ui::fonts::FAMILY,
        iced::Pixels(16.),
    ));
    for overview in [false, true] {
        let c = &shell.cinema;
        assert_eq!(c.atlas.overview, overview);
        let start = c.atlas.expansion.as_ref().unwrap().timeline().start;
        let u = c.universe().unwrap();
        let layout = graph::Layout::new(c, u, shell.size.width);
        let h = graph::map_height(shell.size.height);
        let size = Size::new(shell.size.width, h);
        let mut el = graph::map(&shell, u, &layout, h, true);
        let mut tree = Tree::new(el.as_widget());
        let node = el
            .as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
        let mut messages = vec![];
        let mut event = |e: Event| {
            let mut events = Events::new(&mut messages);
            el.as_widget_mut().update(
                &mut tree,
                &e,
                Layout::new(&node),
                mouse::Cursor::Available(iced::Point::new(4., 4.)),
                &renderer,
                &mut Null,
                &mut events,
                &Rectangle::with_size(size),
            );
            events.redraw_request()
        };
        for t in [0, 25, 50, 75] {
            assert_eq!(
                event(Event::Window(RedrawRequested(start + EXPAND * t / 100))),
                RedrawRequest::NextFrame
            );
        }
        assert_eq!(
            event(Event::Window(RedrawRequested(start + EXPAND * 2))),
            RedrawRequest::Wait
        );
        event(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
        event(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
        assert_eq!(messages.len(), usize::from(!overview));
        for m in messages {
            let _ = shell.update(m);
        }
    }
}

#[test]
#[ignore = "sample both directions of the season animation on an isolated library copy"]
fn render_season_transition() {
    let Some(path) = std::env::var_os("DREAMLIST_ATLAS_FIXTURE") else {
        return;
    };
    let lib = Library::open_for_ui(std::path::Path::new(&path)).unwrap();
    let mut shell = fixture();
    shell.cinema.replace_data(lib.cinema().unwrap());
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let Some(u) = shell
        .cinema
        .universes()
        .iter()
        .find(|u| u.name.starts_with("Квартет попаданцев"))
    else {
        return;
    };
    let l = graph::Layout::new(&shell.cinema, u, shell.size.width);
    let Some(&id) = u.ids.iter().find(|id| {
        shell.cinema.data.titles[id].name.starts_with("Повелитель") && l.seasons(**id).is_some()
    }) else {
        return;
    };
    let first = u.ids[0];
    let _ = shell.update(send(Command::Directory));
    let _ = shell.update(send(Command::Enter(first)));
    render_transition_frames(shell, Some(id));
}

#[test]
#[ignore = "Offscreen mode switch in both directions"]
fn render_header_transition() {
    for light in [false, true] {
        let mut shell = fixture();
        shell.window_focused = true;
        shell.reduce = false;
        shell.system_reduce = false;
        shell.light_theme = light;
        if light {
            shell.size = Size::new(900., 640.);
            shell.cinema.atlas.query = "Орбита".into();
        }
        render_transition_frames(shell, None);
    }
}

fn render_transition_frames(mut shell: Shell, season: Option<Uuid>) {
    use iced::advanced::renderer::Headless;
    use iced::advanced::{
        Layout, Renderer as _, Shell as Events, clipboard::Null, layout::Limits, widget::Tree,
    };
    use iced::{Event, Rectangle, mouse, window::Event::RedrawRequested};
    let profile = std::env::var_os("DREAMLIST_ATLAS_GPU").is_some();
    let mut renderer = if profile {
        async_io::block_on(iced::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
            Some("wgpu"),
        ))
        .expect("WGPU adapter for the optional GPU test")
    } else {
        iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(
            crate::ui::fonts::FAMILY,
            iced::Pixels(16.),
        ))
    };
    let mut tree = Tree::empty();
    let size = shell.size;
    let (w, h) = (size.width as u32, size.height as u32);
    let suffix = if shell.light_theme { "-light" } else { "" };
    let bounds = Rectangle::with_size(size);
    let dir = std::path::Path::new("target/p12-visual");
    std::fs::create_dir_all(dir).unwrap();
    // Finish the page slide first. Simulated redraw timestamps do not
    // advance the wall clock used when capturing an interrupted transition.
    shell.cinema.atlas.slide = None;
    let (forward, back, duration) = if let Some(id) = season {
        (
            (Command::Select(id), "expand"),
            (Command::Overview(id), "return"),
            crate::ui::effects::atlas::EXPAND,
        )
    } else {
        (
            (Command::Directory, "directory"),
            (Command::Catalog, "cinema"),
            crate::ui::effects::atlas::SLIDE,
        )
    };
    for (action, name) in [
        (None, "warmup"),
        (Some(forward.0), forward.1),
        (Some(back.0), back.1),
    ] {
        shell.cinema.atlas.expansion = None;
        shell.cinema.atlas.slide = None;
        let start = if let Some(action) = action {
            let _ = shell.update(send(action));
            if season.is_some() {
                shell
                    .cinema
                    .atlas
                    .expansion
                    .as_ref()
                    .unwrap()
                    .timeline()
                    .start
            } else {
                let s = shell.cinema.atlas.slide.unwrap();
                assert!(s.split);
                s.start
            }
        } else {
            Instant::now()
        };
        let mut el = if profile {
            // Restore the normal thumbnail cache bypassed by one-shot demo renders.
            motion(MotionFx::AtlasPosters(false), shell.view())
        } else {
            shell.view()
        };
        let widget = el.as_widget_mut();
        tree.diff(&*widget);
        let node = widget.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
        let layout = Layout::new(&node);
        let theme = shell.theme();
        let style = iced::advanced::renderer::Style {
            text_color: theme.palette().text,
        };
        let steps = if name == "warmup" {
            vec![0; if profile { 6 } else { 1 }]
        } else if profile {
            (0..=100).step_by(4).collect()
        } else if season.is_none() {
            vec![0, 18, 34, 47, 60, 78, 90, 100]
        } else {
            vec![0, 35, 65, 100]
        };
        let mut samples = vec![];
        for step in steps {
            let tick = Instant::now();
            let cursor = mouse::Cursor::Unavailable;
            widget.update(
                &mut tree,
                &Event::Window(RedrawRequested(start + duration * step / 100)),
                layout,
                cursor,
                &renderer,
                &mut Null,
                &mut Events::new(&mut vec![]),
                &bounds,
            );
            renderer.reset(bounds);
            widget.draw(
                &tree,
                &mut renderer,
                &theme,
                &style,
                layout,
                cursor,
                &bounds,
            );
            if profile {
                // Synchronous GPU readback measures full offscreen cost, not display FPS.
                let frame =
                    renderer.screenshot(Size::new(w * 2, h * 2), 2., theme.palette().background);
                samples.push(tick.elapsed().as_micros());
                assert_eq!(frame.len(), (w * h * 16) as usize);
                continue;
            }
            let iced::Renderer::Secondary(r) = &mut renderer else {
                unreachable!()
            };
            let mut pixels = tiny_skia::Pixmap::new(w, h).unwrap();
            let mut mask = tiny_skia::Mask::new(w, h).unwrap();
            let viewport =
                iced_tiny_skia::graphics::Viewport::with_physical_size(Size::new(w, h), 1.);
            r.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &[bounds],
                theme.palette().background,
            );
            for pixel in pixels.data_mut().chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            pixels
                .save_png(dir.join(format!("atlas-{name}-{step}{suffix}.png")))
                .unwrap();
        }
        if profile {
            eprintln!("Atlas {name}, frame + readback (µs): {samples:?}");
        }
    }
}

#[test]
fn mode_motion_settles_on_focus_loss_and_during_save() {
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let _ = shell.update(send(Command::Directory));
    assert!(shell.cinema.atlas.slide.is_some());
    let _ = shell.update(Message::WindowFocus(false));
    let _ = shell.update(Message::WindowFocus(true));
    assert!(shell.browsing_universes() && shell.cinema.atlas.slide.is_none());
    let _ = shell.update(send(Command::Catalog));
    let start = shell.cinema.atlas.slide.unwrap().start;
    shell.cinema.saving = true;
    let _ = shell.update(send(Command::ModeSettled(start)));
    assert!(shell.cinema.atlas.slide.is_none());
}

#[test]
fn returning_to_scrolled_cinema_folds_only_after_the_header_arrives() {
    let mut shell = fixture();
    shell.window_focused = true;
    shell.reduce = false;
    shell.system_reduce = false;
    let _ = shell.update(msg(Action::ListScrolled(220., 184.)));
    for cmd in [Command::Directory, Command::Catalog] {
        let _ = shell.update(send(cmd));
        let slide = shell.cinema.atlas.slide.unwrap();
        shell.catalog_header.tick(1.);
        assert!(slide.split);
        assert!(!shell.show_catalog_top());
        let _ = shell.update(send(Command::ModeSettled(slide.start)));
    }
    shell.catalog_header.tick(1.);
    assert!(shell.cinema_scrolled());
    assert!(shell.show_catalog_top());
    assert!(!shell.returning_to_catalog());
}

#[test]
fn settings_stage_secondary_appearances_without_changing_primary_order() {
    use Command::*;
    let mut shell = fixture();
    let [title, incoming, hidden] = [100, 101, 102].map(Uuid::from_u128);
    let key = shell.cinema.universe_of(title).unwrap().key;
    let mut data = shell.cinema.data.clone();
    data.catalog.trash.push(hidden);
    data.universes.extra.entry(key).or_default().insert(hidden);
    let links = data.links().clone();
    let initial = data.universes.clone();
    shell.cinema.replace_data(data);
    let _ = shell.update(send(Enter(title)));
    for finish in [Cancel, Save] {
        for cmd in [
            Configure(key),
            Chronologies,
            Membership(title),
            Join(key),
            Chronologies,
            Membership(hidden),
            Join(key),
            Find("тест".into()),
            Membership(incoming),
            Join(key),
            finish.clone(),
        ] {
            let _ = shell.update(send(cmd));
        }
        assert!(!shell.atlas_popup());
        if matches!(finish, Cancel) {
            assert_eq!(shell.cinema.data.universes, initial);
        }
    }
    assert_eq!(
        shell.cinema.data.universes.extra[&key],
        [incoming, hidden].into()
    );
    assert_eq!(shell.cinema.data.universes.views, initial.views);
    assert!(shell.cinema.universe().unwrap().ids.contains(&incoming));
    for cmd in [
        Configure(key),
        Rename("Только свои".into()),
        Chronologies,
        Membership(incoming),
        Join(key),
        EditBranches,
        Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    assert_eq!(shell.cinema.data.links(), &links);
    assert_eq!(shell.cinema.data.universes.extra, initial.extra);
    assert_eq!(shell.cinema.universe().unwrap().name, "Только свои");
    assert!(!shell.cinema.universe().unwrap().ids.contains(&incoming));
}

#[test]
#[ignore = "offscreen universe settings and title card"]
fn render_atlas_membership() {
    use Command::*;
    let render = super::super::super::visual_tests::render;
    for light in [true, false] {
        let mut shell = fixture();
        shell.light_theme = light;
        shell.reduce = true;
        if light {
            shell.size = Size::new(900., 640.);
        }
        let [id, a, b] = [100, 101, 102].map(Uuid::from_u128);
        let mut data = shell.cinema.data.clone();
        data.join(a, b);
        let key = data.links().find(id).unwrap().0.id;
        let other = data.links().find(a).unwrap().0.id;
        data.catalog.links.set_crossover(key, other, true);
        shell.cinema.replace_data(data);
        let key = shell.cinema.universe_of(id).unwrap().key;
        let _ = shell.update(msg(Action::Open(id)));
        let resting = render(&shell, "atlas-card-links").0;
        let _ = shell.update(msg(Action::HoverUniverse(id, true)));
        let hovered = render(&shell, "atlas-card-universe-hover").0;
        for key in ["cover-universe", "cinema-cover-art", "episode-counter"] {
            assert_eq!(resting[key], hovered[key]);
        }
        let _ = shell.update(msg(Action::HoverUniverse(id, false)));
        shell.reduce = false;
        shell.system_reduce = false;
        shell.window_focused = true;
        let _ = shell.update(msg(Action::Edit));
        shell.cinema.tick(0.29);
        let entering = render(&shell, "atlas-card-enter-edit").0;
        assert_eq!(resting["cinema-cover-art"], entering["cinema-cover-art"]);
        shell.cinema.tick(1.);
        let _ = shell.update(msg(Action::Close));
        shell.cinema.tick(0.55);
        let exiting = render(&shell, "atlas-card-leave-edit").0;
        assert_eq!(resting["cinema-cover-art"], exiting["cinema-cover-art"]);
        shell.cinema.tick(1.);
        shell.reduce = true;
        for (cmd, label) in [
            (Enter(id), "atlas-panorama"),
            (Configure(key), "atlas-branches"),
            (Matrix(true), "atlas-branches-matrix"),
            (Matrix(false), "atlas-branches-return"),
            (Chronologies, "atlas-titles"),
            (Membership(id), "atlas-membership"),
        ] {
            let _ = shell.update(send(cmd));
            render(&shell, label);
        }
    }
}

#[test]
fn settings_reopen_draft_title_and_keep_available_destinations_stable() {
    use Command::*;
    let mut shell = fixture();
    let [title, incoming, other] = [100, 101, 102].map(Uuid::from_u128);
    let mut data = shell.cinema.data.clone();
    data.join(incoming, other);
    let key = data.links().find(title).unwrap().0.id;
    let primary = data.links().find(incoming).unwrap().0.id;
    shell.cinema.replace_data(data);
    for cmd in [
        Enter(title),
        Configure(key),
        Chronologies,
        Membership(incoming),
        Join(key),
        Chronologies,
        Membership(incoming),
        Join(primary),
        Join(key),
    ] {
        let _ = shell.update(send(cmd));
    }
    let Some(Sheet::Branches {
        page: SettingsPage::Membership(id, choices),
        extra,
        ..
    }) = &shell.cinema.atlas.sheet
    else {
        panic!("missing membership settings")
    };
    assert_eq!(*id, incoming);
    assert!(choices.iter().any(|c| c.key == primary && c.primary));
    assert!(choices.iter().any(|c| c.key == key && !c.primary));
    assert!(extra.is_empty());
    let _ = shell.update(send(Join(key)));
    let _ = shell.update(send(Save));
    assert_eq!(shell.cinema.data.universes.extra[&key], [incoming].into());
    assert_eq!(
        shell.cinema.data.links().find(incoming).unwrap().0.id,
        primary
    );
}

#[test]
fn studio_matrix_and_preview_edit_the_same_draft_without_touching_other_branches() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let u = shell.cinema.universe_of(id).unwrap();
    let key = u.key;
    let original = shell.cinema.data.universes.clone();
    let branches = u.branches.len();
    let links = shell.cinema.data.links().clone();
    let old = u.members(&u.branches[0]);
    for cmd in [
        Enter(id),
        Configure(key),
        Matrix(true),
        Add,
        Name("Важные".into()),
        Tab(0),
        Cell(branches, Assignment::Title(id)),
        Matrix(false),
        Paint(4),
        PreviewPage(2),
        Title(id),
        Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    assert_eq!(original, shell.cinema.data.universes);
    assert!(!shell.cinema.atlas.error.is_empty());
    let Some(Sheet::Branches {
        studio, items, tab, ..
    }) = &shell.cinema.atlas.sheet
    else {
        panic!()
    };
    assert_eq!(branches, *tab);
    assert!(!studio.matrix);
    assert!(items[*tab].titles.is_empty());
    for cmd in [
        Title(id),
        Matrix(true),
        Cell(usize::MAX, Assignment::Title(id)),
        Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    assert!(!shell.atlas_popup());
    let u = shell.cinema.universe_of(id).unwrap();
    assert_eq!(u.members(&u.branches[0]), old);
    assert_eq!(u.branches[branches].name, "Важные");
    assert_eq!(u.branches[branches].color, 4);
    assert_eq!(u.members(&u.branches[branches]), HashSet::from([id]));
    assert_eq!(shell.cinema.data.links(), &links);
}

#[test]
fn studio_animated_exit_only_runs_for_the_last_step() {
    use Command::*;
    use iced::keyboard::{Key, Location, Modifiers, key};
    let shortcut = |save: bool| {
        let (key, code, modifiers) = if save {
            (
                Key::Character("s".into()),
                key::Code::KeyS,
                Modifiers::COMMAND,
            )
        } else {
            (
                Key::Named(key::Named::Escape),
                key::Code::Escape,
                Modifiers::empty(),
            )
        };
        Message::Key(iced::keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    };
    let click = |cmd| Message::Animate(Box::new(send(cmd)), false);
    let mut shell = fixture();
    shell.system_reduce = false;
    let id = Uuid::from_u128(100);
    let key = shell.cinema.universe_of(id).unwrap().key;
    let _ = shell.update(send(Enter(id)));
    for exit in [
        click(RequestClose),
        shortcut(false),
        shortcut(true),
        click(Save),
    ] {
        let _ = shell.update(send(Configure(key)));
        let _ = shell.update(exit);
        let end = shell.pending_motion.as_ref().unwrap().end;
        assert!(shell.atlas_popup());
        for event in [
            shortcut(false),
            shortcut(true),
            click(RequestClose),
            send(Add),
        ] {
            let _ = shell.update(event);
            assert_eq!(shell.pending_motion.as_ref().unwrap().end, end);
        }
        let _ = shell.update(Message::Tick(end));
        assert!(!shell.atlas_popup());
        assert!(shell.pending_motion.is_none());
    }
    let _ = shell.update(send(Configure(key)));
    let _ = shell.update(send(Rename("Новый мир".into())));
    let _ = shell.update(shortcut(false));
    assert!(shell.atlas_popup());
    assert!(shell.pending_motion.is_none());
    let _ = shell.update(shortcut(true));
    assert!(shell.pending_motion.is_none());
    let _ = shell.update(click(DiscardDraft));
    let end = shell.pending_motion.as_ref().unwrap().end;
    let _ = shell.update(Message::Tick(end));
    assert!(!shell.atlas_popup());
    assert_ne!(shell.cinema.universe_of(id).unwrap().name, "Новый мир");

    let _ = shell.update(send(Configure(key)));
    shell.reduce = true;
    let _ = shell.update(shortcut(false));
    assert!(!shell.atlas_popup());
    assert!(shell.pending_motion.is_none());
}

#[test]
fn studio_confirmation_guards_shortcuts_and_cancel_keeps_library_intact() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let u = shell.cinema.universe_of(id).unwrap();
    let key = u.key;
    let initial = u.branches.len();
    let saved = shell.cinema.data.universes.clone();
    for cmd in [
        Enter(id),
        Configure(key),
        Add,
        AskRemove,
        Save,
        Resume,
        AskRemove,
        Remove,
        Rename("Новый мир".into()),
        RequestClose,
        Save,
    ] {
        let _ = shell.update(send(cmd));
    }
    let Some(Sheet::Branches { studio, items, .. }) = &shell.cinema.atlas.sheet else {
        panic!()
    };
    assert_eq!(items.len(), initial);
    assert!(studio.prompt == Some(Prompt::Discard));
    let _ = shell.update(send(DiscardDraft));
    assert!(!shell.atlas_popup());
    assert_eq!(shell.cinema.data.universes, saved);
}

#[test]
fn studio_reverted_edits_do_not_freeze_generated_branches() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let key = shell.cinema.universe_of(id).unwrap().key;
    let saved = shell.cinema.data.universes.clone();
    let _ = shell.update(send(Enter(id)));
    for action in [RequestClose, Save] {
        for cmd in [
            Configure(key),
            Title(id),
            Matrix(true),
            Cell(0, Assignment::Title(id)),
            Add,
            AskRemove,
            Remove,
            action,
        ] {
            let _ = shell.update(send(cmd));
        }
        assert!(!shell.atlas_popup());
        assert!(!shell.cinema.saving);
        assert_eq!(shell.cinema.data.universes, saved);
    }
}

#[test]
fn studio_keeps_whole_work_when_reverting_one_season_alongside_other_edits() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let [a, b] = [101, 102].map(Uuid::from_u128);
    let mut data = shell.cinema.data.clone();
    data.join(a, b);
    let key = data.links().find(id).unwrap().0.id;
    let other = data.links().find(a).unwrap().0.id;
    data.catalog.links.set_crossover(key, other, true);
    shell.cinema.replace_data(data);
    let u = shell.cinema.universe_of(id).unwrap();
    let key = u.key;
    let start = u.branches[0].clone();
    let assigned = u.members(&start);
    let other = *u.ids.iter().find(|i| !assigned.contains(i)).unwrap();
    assert!(!start.works.is_empty());
    for cmd in [
        Enter(id),
        Configure(key),
        Title(other),
        Title(id),
        Title(id),
    ] {
        let _ = shell.update(send(cmd));
    }
    let Some(Sheet::Branches { items, .. }) = &shell.cinema.atlas.sheet else {
        panic!()
    };
    assert_eq!(items[0].works, start.works);
    assert!(items[0].titles.contains(&other));
}

#[test]
fn studio_background_reload_never_leaves_an_invisible_modal() {
    use Command::*;
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let other = Uuid::from_u128(105);
    let key = shell.cinema.universe_of(id).unwrap().key;
    for cmd in [
        Enter(id),
        Configure(key),
        Rename("Черновик".into()),
        Add,
        Title(id),
        Title(other),
        Chronologies,
        Membership(other),
    ] {
        let _ = shell.update(send(cmd));
    }
    let Some(Sheet::Branches {
        page: SettingsPage::Membership(..),
        studio,
        tab,
        ..
    }) = &shell.cinema.atlas.sheet
    else {
        panic!("expected the membership editor");
    };
    assert_eq!(studio.counts[*tab], 2);
    let mut data = shell.cinema.data.clone();
    data.catalog.trash.push(other);
    shell.cinema.replace_data(data);
    let Some(Sheet::Branches {
        page: SettingsPage::Titles,
        studio,
        tab,
        ..
    }) = &shell.cinema.atlas.sheet
    else {
        panic!("the title list should remain open");
    };
    assert_eq!(studio.counts[*tab], 1, "count only live draft members");
    assert!(shell.atlas_overlay().is_some());
    shell.cinema.replace_data(Cinema::default());
    assert!(!shell.atlas_popup());
}

#[test]
fn studio_preserves_external_memberships_and_rejects_stale_branch_writes() {
    use Command::*;
    let mut shell = fixture();
    let [id, local, external] = [100, 101, 102].map(Uuid::from_u128);
    let key = shell.cinema.universe_of(id).unwrap().key;
    for cmd in [
        Enter(id),
        Configure(key),
        Chronologies,
        Membership(local),
        Join(key),
    ] {
        let _ = shell.update(send(cmd));
    }
    let mut reload = shell.cinema.data.clone();
    reload
        .universes
        .extra
        .entry(key)
        .or_default()
        .insert(external);
    shell.cinema.replace_data(reload);
    let _ = shell.update(send(Save));
    assert_eq!(
        shell.cinema.data.universes.extra[&key],
        [external, local].into()
    );

    for cmd in [Configure(key), Rename("Локальное имя".into())] {
        let _ = shell.update(send(cmd));
    }
    let mut reload = shell.cinema.data.clone();
    reload.universes.views.entry(key).or_default().name = "Другое имя".into();
    shell.cinema.replace_data(reload);
    let _ = shell.update(send(Save));
    assert_eq!(shell.cinema.data.universes.views[&key].name, "Другое имя");
    assert!(shell.atlas_popup());
    assert!(!shell.cinema.atlas.error.is_empty());
}
