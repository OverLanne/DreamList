use dreamlist::{
    domain::model::DraftCard,
    storage::{
        cinema::{Cinema, ProjectStyle, Title},
        library::Library,
        trash::Action,
    },
};
use std::collections::HashMap;

#[test]
fn upgrade_preserves_notes_trash_counters_and_cinema_across_reopen() {
    let root = tempfile::tempdir().unwrap();
    let mut lib = Library::create(root.path()).unwrap();
    let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
    draft.note = "Содержимое".into();
    let first = draft.id;
    lib.save_new(&draft, &[], &HashMap::new()).unwrap();
    std::fs::write(
        root.path().join(first.to_string()).join("extra.txt"),
        "оригинал",
    )
    .unwrap();
    draft.id = Default::default();
    lib.save_new(&draft, &[], &HashMap::new()).unwrap();
    lib.move_card(draft.id, Action::Trash).unwrap();
    drop(lib);
    let mut lib = Library::open_for_ui(root.path()).unwrap();
    assert_eq!(lib.manifest().version, 2);
    assert!(
        root.path()
            .join(format!("notes/{first}/extra.txt"))
            .is_file()
    );
    assert!(
        root.path()
            .join(format!(".dreamlist/trash/notes/{}/card.json", draft.id))
            .is_file()
    );
    assert_eq!(lib.read_card(first).unwrap().card().note, "Содержимое");
    lib.move_card(draft.id, Action::Restore).unwrap();
    let old = lib.cinema().unwrap();
    let mut new = old.clone();
    let mut t = Title::new("Аниме".into());
    t.name = "Орбита тишины".into();
    assert_eq!(t.project_style(), ProjectStyle::Anime);
    t.style = Some(ProjectStyle::Animation);
    t.downloaded = true;
    t.ratings = [9, 4, 4, 3, 3];
    new.catalog.ids.push(t.id);
    new.titles.insert(t.id, t.clone());
    lib.save_cinema(&old, new, None).unwrap();
    draft.id = Default::default();
    assert_eq!(
        lib.save_new(&draft, &[], &HashMap::new())
            .unwrap()
            .snapshot
            .card()
            .manifest
            .number
            .get(),
        3
    );
    drop(lib);
    let lib = Library::open_for_ui(root.path()).unwrap();
    assert_eq!(lib.cinema().unwrap().titles[&t.id], t);
    assert_eq!(lib.indexed_card_ids().unwrap().len(), 3);
}

#[test]
fn partial_move_resumes_and_collision_preserves_both_paths() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let mut lib = Library::create(root.path()).unwrap();
    let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
    draft.note = "Исходная заметка".into();
    lib.save_new(&draft, &[], &HashMap::new()).unwrap();
    let id = draft.id;
    let from = root.path().join(id.to_string());
    let to = root.path().join(format!("notes/{id}"));
    let bytes = fs::read(from.join("card.json")).unwrap();
    let plan = serde_json::json!({"library":lib.manifest().id,"moves":[{"id":id,"trash":false,"hash":dreamlist::storage::transaction::hash(&bytes)}]});
    drop(lib);
    fs::write(
        root.path().join(".dreamlist/layout-migration.json"),
        serde_json::to_vec(&plan).unwrap(),
    )
    .unwrap();
    fs::create_dir_all(&to).unwrap();
    assert!(Library::open_for_ui(root.path()).is_err());
    assert!(from.is_dir() && to.is_dir());
    fs::remove_dir(&to).unwrap();
    fs::rename(from, &to).unwrap();
    let lib = Library::open_for_ui(root.path()).unwrap();
    assert_eq!(lib.read_card(id).unwrap().card().note, draft.note);
    assert_eq!(fs::read(to.join("card.json")).unwrap(), bytes);
    assert!(
        !root
            .path()
            .join(".dreamlist/layout-migration.json")
            .exists()
    );
}

#[test]
fn ordered_seasons_share_release_dates_but_keep_personal_status() {
    let mut data = Cinema::default();
    let mut a = Title::new("Сериалы".into());
    a.film = false;
    a.end = "2001".into();
    a.status = 1;
    let mut b = a.clone();
    b.id = uuid::Uuid::new_v4();
    b.end = "2016-11-24".into();
    assert!(!b.downloaded);
    let mut c = b.clone();
    c.id = uuid::Uuid::new_v4();
    c.end = "2016-11-25".into();
    for t in [&a, &b, &c] {
        data.titles.insert(t.id, t.clone());
    }
    data.join(a.id, b.id);
    data.join(b.id, c.id);
    assert_eq!(data.parts(a.id), &[a.id, b.id, c.id]);
    assert_eq!(data.parts(a.id), data.parts(c.id));
    let anniversary = "2026-11-25".parse().unwrap();
    assert!(!data.release_label(&a, anniversary).contains("Завершён"));
    assert!(
        data.release_label(&a, anniversary.succ_opt().unwrap())
            .contains("Завершён")
    );
    data.titles.get_mut(&b.id).unwrap().announced = true;
    assert!(data.release_label(&a, anniversary).contains("Анонс"));
    data.catalog.trash.push(b.id);
    let after_anniversary = anniversary.succ_opt().unwrap();
    assert!(
        data.release_label(&a, after_anniversary)
            .contains("Завершён")
    );
    for title in data.titles.values_mut() {
        title.series = "Сериал".into();
    }
    assert!(
        data.release_label(&data.titles[&a.id], after_anniversary)
            .contains("Завершён")
    );
    assert_eq!(a.status, 1);
    for (ratings, expected) in [
        ([5, 1, 1, 1, 1], Some(41)),
        ([5, 0, 5, 0, 0], Some(59)),
        ([9, 4, 4, 3, 3], Some(92)),
        ([0, 5, 5, 5, 5], None),
        ([1, 1, 1, 1, 1], Some(10)),
    ] {
        a.ratings = ratings;
        assert_eq!(a.score(), expected)
    }
}

#[test]
fn title_trash_round_trip_preserves_cover_and_season_order() {
    let root = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(root.path()).unwrap();
    let old = lib.cinema().unwrap();
    let mut next = old.clone();
    let mut a = Title::new("Аниме".into());
    a.name = "Первый сезон".into();
    let mut b = Title::new("Аниме".into());
    b.name = "Второй сезон".into();
    b.cover = true;
    next.catalog.ids = vec![a.id, b.id];
    for t in [&a, &b] {
        next.titles.insert(t.id, t.clone());
    }
    next.join(a.id, b.id);
    let saved = lib
        .save_cinema(
            &old,
            next,
            Some((
                b.id,
                include_bytes!("../assets/icons/header-book.png").to_vec(),
            )),
        )
        .unwrap();
    let file = format!(
        "cover-{}.png",
        saved.titles[&b.id].cover_digest.as_ref().unwrap()
    );
    let mut next = saved.clone();
    next.catalog.trash.push(b.id);
    lib.save_cinema(&saved, next, None).unwrap();
    assert!(
        root.path()
            .join(format!(".dreamlist/trash/titles/{}/{}", b.id, file))
            .is_file()
    );
    drop(lib);
    let lib = Library::open_for_ui(root.path()).unwrap();
    assert!(lib.trash_cards().unwrap().is_empty());
    let saved = lib.cinema().unwrap();
    assert_eq!(saved.visible_parts(a.id), [a.id]);
    let mut next = saved.clone();
    next.catalog.trash.clear();
    let restored = lib.save_cinema(&saved, next, None).unwrap();
    assert_eq!(restored.visible_parts(a.id), [a.id, b.id]);
    assert!(
        root.path()
            .join(format!("titles/{}/{}", b.id, file))
            .is_file()
    );
}

#[test]
fn legacy_ui_open_waits_for_consent_bound_to_the_library() {
    use dreamlist::app::session::{LibraryOpen, Session};
    use dreamlist::storage::settings::{Settings, SettingsStore};

    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
    draft.note = "Старая заметка".into();
    library.save_new(&draft, &[], &HashMap::new()).unwrap();
    drop(library);
    SettingsStore::open(settings.path())
        .unwrap()
        .save(&Settings {
            library_path: Some(root.path().to_owned()),
            reduce_motion: false,
        })
        .unwrap();

    let (LibraryOpen::Confirm(request), _) = Session::boot_with_consent(settings.path()).unwrap()
    else {
        panic!("expected confirmation")
    };
    assert!(root.path().join(draft.id.to_string()).is_dir());
    assert!(!root.path().join("notes").exists());
    assert!(
        !root
            .path()
            .join(".dreamlist/layout-migration.json")
            .exists()
    );
    assert!(
        Session::open_with_consent(
            settings.path(),
            &request.path,
            false,
            false,
            Some(Default::default())
        )
        .is_err()
    );
    assert!(!root.path().join("notes").exists());
    let LibraryOpen::Ready(session) = Session::open_with_consent(
        settings.path(),
        &request.path,
        false,
        false,
        Some(request.id),
    )
    .unwrap() else {
        panic!("expected upgraded session")
    };
    assert_eq!(session.cards[0].note, draft.note);
    assert!(
        root.path()
            .join("notes")
            .join(draft.id.to_string())
            .is_dir()
    );
    drop(session);
    assert!(matches!(
        Session::boot_with_consent(settings.path()).unwrap().0,
        LibraryOpen::Ready(_)
    ));
}
