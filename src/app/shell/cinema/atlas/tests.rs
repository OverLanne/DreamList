use super::*;
use crate::storage::library::Library;
fn fixture() -> Shell {
    let mut shell = Shell::with_demo(true);
    shell.nav.page = Page::Cinema;
    shell.size = Size::new(1280., 850.);
    shell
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
#[ignore = "Offscreen episode constellation"]
fn render_episode_hover() {
    let mut shell = fixture();
    let id = Uuid::from_u128(100);
    let _ = shell.update(send(Command::Enter(id)));
    let render = super::super::super::visual_tests::render;
    let before = render(&shell, "atlas-rest");
    let after = render(&shell, "atlas-hover");
    assert_eq!(before.0["atlas-star-five"], after.0["atlas-star-five"]);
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
    shell.cinema.atlas.covers = true;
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
