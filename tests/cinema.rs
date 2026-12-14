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
    t.favorite = true;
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
    b.end = "2020-11-24".into();
    assert!(!b.downloaded);
    let mut c = b.clone();
    c.id = uuid::Uuid::new_v4();
    c.end = "2020-11-25".into();
    for t in [&a, &b, &c] {
        data.titles.insert(t.id, t.clone());
    }
    data.join(a.id, b.id);
    data.join(b.id, c.id);
    assert_eq!(data.parts(a.id), [a.id, b.id, c.id]);
    assert_eq!(data.parts(a.id), data.parts(c.id));
    let anniversary = "2026-11-25".parse().unwrap();
    assert!(!data.release_label(&a, anniversary).contains("Завершён"));
    assert!(
        data.release_label(&a, anniversary.succ_opt().unwrap())
            .contains("Завершён")
    );
    data.titles.get_mut(&b.id).unwrap().upcoming = true;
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
fn chronology_upgrade_preserves_interleaving_and_can_migrate_a_separate_copy() {
    use dreamlist::storage::cinema::LINKS_BACKUP;
    use serde_json::json;
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let copies = tempfile::tempdir().unwrap();
    let library = Library::create_for_ui(root.path()).unwrap();
    let empty = library.cinema().unwrap();
    let mut seed = empty.clone();
    for (name, series) in [
        ("Аанг — книга 1", "Аанг"),
        ("Фильм", ""),
        ("Аанг — книга 2", "Аанг"),
        ("Другой сериал", ""),
    ] {
        let mut title = Title::new("Аниме".into());
        title.name = name.into();
        title.series = series.into();
        title.film = name == "Фильм";
        seed.catalog.ids.push(title.id);
        seed.titles.insert(title.id, title);
    }
    let expected_order = seed.catalog.ids.clone();
    let [first, film, second, unresolved] = expected_order[..] else {
        unreachable!()
    };
    let saved = library.save_cinema(&empty, seed, None).unwrap();
    let catalog_path = root.path().join(".dreamlist/titles-catalog.json");
    let legacy = serde_json::to_vec_pretty(&json!({
        "version": 1, "categories": saved.catalog.categories,
        "ids": expected_order, "groups": [expected_order], "trash": [unresolved],
    }))
    .unwrap();
    // Put the last title in the legacy trash directory before loading this fixture.
    let trash = root.path().join(".dreamlist/trash/titles");
    fs::create_dir_all(&trash).unwrap();
    fs::rename(
        root.path().join("titles").join(unresolved.to_string()),
        trash.join(unresolved.to_string()),
    )
    .unwrap();
    fs::write(&catalog_path, &legacy).unwrap();
    let old = library.cinema().unwrap();
    assert!(old.needs_link_upgrade());
    assert!(library.save_cinema(&old, old.clone(), None).is_err());

    let copied = library
        .copy_and_upgrade_cinema(&old, copies.path())
        .unwrap();
    let copy = Library::open_for_ui(&copied).unwrap();
    let newer = copy.cinema().unwrap();
    assert_eq!(fs::read(&catalog_path).unwrap(), legacy);
    assert_eq!(fs::read(copied.join(LINKS_BACKUP)).unwrap(), legacy);
    assert!(!root.path().join(LINKS_BACKUP).exists());
    assert_eq!(newer.titles, old.titles);
    assert!(!newer.needs_link_upgrade());
    let (chronology, work) = newer.links().find(first).unwrap();
    assert_eq!(chronology.order, expected_order);
    assert_eq!(
        chronology.ordered_parts(work).collect::<Vec<_>>(),
        [first, second]
    );
    assert_eq!(
        chronology
            .runs(|id| id != unresolved)
            .iter()
            .map(|(_, id)| *id)
            .collect::<Vec<_>>(),
        [first, film, second]
    );
    assert!(newer.links().find(unresolved).unwrap().1.unresolved);
    assert!(newer.catalog.trash.contains(&unresolved));
    let mut edited_legacy = legacy.clone();
    edited_legacy.push(b'\n');
    fs::write(&catalog_path, &edited_legacy).unwrap();
    assert!(library.migrate_cinema_links(&old).is_err());
    assert!(!root.path().join(LINKS_BACKUP).exists());
    let fresh = library.cinema().unwrap();
    let changed = library.migrate_cinema_links(&fresh).unwrap();
    assert!(!changed.needs_link_upgrade());
    assert_eq!(
        fs::read(root.path().join(LINKS_BACKUP)).unwrap(),
        edited_legacy
    );
    assert_eq!(library.cinema().unwrap().links(), changed.links());
}

#[test]
fn newer_format_offers_a_compatible_archive_without_overwriting_current_data() {
    use dreamlist::app::session::{LibraryOpen, Session};
    use dreamlist::storage::compatibility::{Format, restore_copy};
    use std::fs;

    let holder = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let root = holder.path().join("DreamList");
    let mut library = Library::create_for_ui(&root).unwrap();
    let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
    draft.note = "Архивная заметка".into();
    let id = draft.id;
    let media_id = dreamlist::domain::ids::MediaId::new();
    let media = dreamlist::domain::model::Media {
        id: media_id,
        path: format!("media/{media_id}.png"),
        original_name: "cover.png".into(),
        kind: dreamlist::domain::model::MediaKind::Photo,
        width: 1,
        height: 1,
        duration_ms: None,
    };
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::new(1, 1))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let bytes = bytes.into_inner();
    draft.media.push(media.clone());
    draft.cover = Some(media_id);
    library
        .save_new(&draft, &[], &HashMap::from([(media_id, bytes.clone())]))
        .unwrap();
    let cache = root.join(format!("notes/{id}/previews"));
    fs::create_dir(&cache).unwrap();
    fs::write(cache.join(format!("{media_id}.png")), &bytes).unwrap();
    fs::write(cache.join("user-file.txt"), "must survive").unwrap();
    let archive = library.archive_before_schema_upgrade().unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
    assert!(zip.by_name(&format!("notes/{id}/note.txt")).is_ok());
    assert!(
        !zip.file_names()
            .any(|name| name.starts_with(".dreamlist/archives"))
    );
    assert!(
        zip.by_name(&format!("notes/{id}/previews/{media_id}.png"))
            .is_err()
    );
    assert!(
        zip.by_name(&format!("notes/{id}/previews/user-file.txt"))
            .is_ok()
    );
    assert!(zip.by_name(&format!("notes/{id}/{}", media.path)).is_ok());
    let newer_archive = library.archive_before_schema_upgrade().unwrap();
    fs::write(newer_archive, b"broken").unwrap();
    fs::write(
        root.join("notes").join(id.to_string()).join("note.txt"),
        "Новые данные",
    )
    .unwrap();
    drop(library);
    let manifest = root.join("library.json");
    let mut newer: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    newer["version"] = 3.into();
    fs::write(&manifest, serde_json::to_vec(&newer).unwrap()).unwrap();
    let config = root.join(".dreamlist/compatibility.json");
    let mut history: serde_json::Value =
        serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    history.as_object_mut().unwrap().remove("min_app_version");
    fs::write(&config, serde_json::to_vec(&history).unwrap()).unwrap();
    assert!(
        dreamlist::storage::compatibility::recovery_offer(&root)
            .unwrap()
            .unwrap()
            .min_app_version
            .is_none()
    );
    history["min_app_version"] = "2.0.0".into();
    fs::write(&config, serde_json::to_vec(&history).unwrap()).unwrap();
    let LibraryOpen::Restore(offer) =
        Session::open_with_consent(settings.path(), &root, false, false, None).unwrap()
    else {
        panic!("expected compatible archive offer")
    };
    assert_eq!(offer.min_app_version.as_deref(), Some("2.0.0"));
    assert_eq!(
        offer.archive.format,
        Format {
            layout: 2,
            cinema: 0
        }
    );
    assert_eq!(
        archive.file_stem().unwrap().to_string_lossy(),
        offer.archive.id.to_string()
    );
    let restored = restore_copy(&offer).unwrap();
    assert_ne!(root, restored);
    assert_eq!(
        fs::read(restored.join(format!("notes/{id}/{}", media.path))).unwrap(),
        bytes
    );
    assert!(
        !restored
            .join(format!("notes/{id}/previews/{media_id}.png"))
            .exists()
    );
    let rebuilt = Library::open_for_ui(&restored).unwrap();
    assert_eq!(
        rebuilt.read_card(id).unwrap().card().note,
        "Архивная заметка"
    );
    assert_eq!(
        fs::read_to_string(root.join("notes").join(id.to_string()).join("note.txt")).unwrap(),
        "Новые данные"
    );

    // A future cinema catalog can be incompatible even if the folder layout is still readable.
    newer["version"] = 2.into();
    fs::write(&manifest, serde_json::to_vec(&newer).unwrap()).unwrap();
    fs::write(
        root.join(".dreamlist/titles-catalog.json"),
        br#"{"version":3}"#,
    )
    .unwrap();
    assert!(matches!(
        Session::open_with_consent(settings.path(), &root, false, false, None).unwrap(),
        LibraryOpen::Restore(_)
    ));
}

#[test]
fn chronology_unlink_and_rename_are_shared_without_changing_card_identity() {
    use dreamlist::storage::cinema::Links;
    let mut links = Links::default();
    let [a1, a2, film, p1, p2] = [1, 2, 3, 4, 5].map(uuid::Uuid::from_u128);
    assert!(links.add_part(a1, "Аватар", a2));
    assert!(links.add_work(a1, "Аватар", film));
    assert!(links.add_work(a1, "Аватар", p1));
    assert!(links.add_part(p1, "Пави", p2));
    assert!(links.set_short(a2, "Аанг", "  Аанг   "));
    assert_eq!(links.find(a1).unwrap().1.short, "Аанг");
    let original_id = links.find(a1).unwrap().0.id;
    let pavi_work = links.find(p1).unwrap().1.id;
    assert!(links.unlink_part(a1, p2));
    assert!(links.find(p2).is_none());
    assert_eq!(links.find(p1).unwrap().0.order, [a1, a2, film, p1]);
    assert!(links.add_part(p1, "Пави", p2));
    assert!(links.unlink_work(a1, pavi_work, "Пави"));
    assert_eq!(links.find(p2).unwrap().0.order, [p1, p2]);
    assert_eq!(links.find(p2).unwrap().1.id, pavi_work);
    assert_eq!(links.find(a2).unwrap().0.order, [a1, a2, film]);
    assert!(links.rename(a2, "  ААНГ ").is_ok());
    let aang_work = links.find(a2).unwrap().1.id;
    assert!(links.unlink_work(a2, aang_work, "Аанг"));
    assert_eq!(links.find(a1).unwrap().0.name, "Аанг (2)");
    assert_eq!(links.find(a2).unwrap().0.order, [a1, a2]);
    assert_eq!(links.find(film).unwrap().0.id, original_id);
    assert_eq!(links.find(film).unwrap().0.order, [film]);
    assert!(links.rename(a2, "  паВи ").is_err());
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
    assert!(lib.purge_cinema_title(b.id).is_err());
    let mut next = restored.clone();
    next.catalog.trash.push(b.id);
    lib.save_cinema(&restored, next, None).unwrap();
    let purged = lib.purge_cinema_title(b.id).unwrap();
    assert!(!purged.titles.contains_key(&b.id));
    assert_eq!(purged.visible_parts(a.id), [a.id]);
    assert!(
        !root
            .path()
            .join(format!(".dreamlist/trash/titles/{}", b.id))
            .exists()
    );
    drop(lib);
    assert_eq!(
        Library::open_for_ui(root.path())
            .unwrap()
            .cinema()
            .unwrap()
            .catalog
            .ids,
        [a.id]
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

#[test]
fn clearing_shared_trash_removes_only_deleted_notes_and_titles() {
    use dreamlist::app::maintenance;

    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let mut draft = DraftCard::new("2026-11-25T08:00:00+03:00".parse().unwrap());
    draft.note = "Удалённая заметка".into();
    library.save_new(&draft, &[], &HashMap::new()).unwrap();
    library.move_card(draft.id, Action::Trash).unwrap();

    let baseline = library.cinema().unwrap();
    let mut next = baseline.clone();
    let mut active = Title::new("Фильмы".into());
    active.name = "Активный фильм".into();
    let mut deleted = Title::new("Фильмы".into());
    deleted.name = "Удалённый фильм".into();
    for title in [&active, &deleted] {
        next.catalog.ids.push(title.id);
        next.titles.insert(title.id, title.clone());
    }
    next.catalog.links.add_work(active.id, "Цикл", deleted.id);
    let saved = library.save_cinema(&baseline, next, None).unwrap();
    let mut next = saved.clone();
    next.catalog.trash.push(deleted.id);
    library.save_cinema(&saved, next, None).unwrap();

    let result = maintenance::clear_trash(&mut library, &[draft.id], &[deleted.id]).unwrap();
    assert!(result.snapshot.warning.is_none());
    assert!(result.snapshot.trash.is_empty());
    let cinema = result.cinema.unwrap();
    assert!(cinema.catalog.trash.is_empty());
    assert_eq!(cinema.catalog.ids, [active.id]);
    assert_eq!(cinema.links().find(active.id).unwrap().0.order, [active.id]);
    assert!(
        !root
            .path()
            .join(format!(".dreamlist/trash/titles/{}", deleted.id))
            .exists()
    );
}

#[test]
fn announcement_index_and_agent_import_follow_active_project_members() {
    use dreamlist::storage::cinema::review::PATH;
    use serde_json::{Value, json};
    let root = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(root.path()).unwrap();
    let empty = lib.cinema().unwrap();
    let rows = || -> Vec<Value> {
        std::fs::read_to_string(root.path().join(PATH))
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect()
    };
    assert_eq!(rows().len(), 1);
    let mut data = empty.clone();
    let mut a = Title::new("Фильмы".into());
    a.name = "Первый фильм".into();
    let mut b = Title::new("Фильмы".into());
    b.name = "Спешл".into();
    b.upcoming = true;
    for t in [&a, &b] {
        data.catalog.ids.push(t.id);
        data.titles.insert(t.id, t.clone());
    }
    data.join(a.id, b.id);
    let (_, work) = data.links().find(b.id).unwrap();
    assert_eq!(work.display_name(&a), a.name);
    assert_eq!(work.display_name(&b), b.name);
    let mut named = work.clone();
    named.short = "Общее короткое имя".into();
    assert_eq!(named.display_name(&b), "Общее короткое имя");
    let member = data.titles.get_mut(&b.id).unwrap();
    member.link_name = "Специальный выпуск".into();
    assert_eq!(named.display_name(member), "Специальный выпуск");
    let saved = lib.save_cinema(&empty, data, None).unwrap();
    let reloaded = lib.cinema().unwrap();
    assert_eq!(reloaded.titles[&b.id].name_in_links(), "Специальный выпуск");
    assert_eq!(reloaded.titles[&a.id].name_in_links(), a.name);
    assert_eq!(saved.announcement(&a), Some(false));
    assert_eq!(saved.announcement(&b), Some(true));
    // An old project flag cannot keep a notice alive after its last upcoming member disappears.
    let mut flags = saved.clone();
    flags.titles.get_mut(&a.id).unwrap().announced = true;
    flags.catalog.trash.push(b.id);
    assert_eq!(flags.announcement(&flags.titles[&a.id]), None);
    assert!(flags.titles_in_announced_projects().is_empty());
    flags.catalog.trash.clear();
    assert_eq!(flags.announcement(&flags.titles[&a.id]), Some(false));
    flags.titles.get_mut(&b.id).unwrap().upcoming = false;
    assert_eq!(flags.announcement(&flags.titles[&a.id]), None);
    assert!(flags.titles_in_announced_projects().is_empty());
    let projection = rows();
    let season = projection
        .iter()
        .find(|r| r["kind"] == "title" && r["id"] == json!(b.id))
        .unwrap();
    let project = projection.iter().find(|r| r["kind"] == "project").unwrap();
    let evidence = json!({"source":"https://example.org/film","checked_at":"2026-12-10"});
    let batch = |changes: Value| {
        serde_json::to_vec(&json!({"library_id":lib.manifest().id,"changes":changes})).unwrap()
    };
    let change = json!({"kind":"title","id":b.id,"revision":season["revision"],"upcoming":false,"premiere":"2027","evidence":evidence});
    let invalid = json!({"kind":"project","id":project["id"],"revision":project["revision"],"state":"?","evidence":evidence});
    assert!(
        lib.apply_cinema_review(&batch(json!([change, invalid])))
            .is_err()
    );
    assert_eq!(projection, rows());
    assert!(
        lib.apply_cinema_review(&batch(json!([change])))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        lib.apply_cinema_review(&batch(json!([change])))
            .unwrap()
            .len(),
        1
    );
    let updated = lib.cinema().unwrap();
    assert_eq!(updated.announcement(&a), None);
    let mut removed = updated.clone();
    removed.catalog.trash.push(b.id);
    let trashed = lib.save_cinema(&updated, removed, None).unwrap();
    assert!(!rows().iter().any(|r| r["id"] == json!(b.id)));
    let mut restore = trashed.clone();
    restore.catalog.trash.clear();
    lib.save_cinema(&trashed, restore, None).unwrap();
    let before = rows();
    std::fs::remove_file(root.path().join(PATH)).unwrap();
    lib.cinema().unwrap();
    assert_eq!(rows(), before);
    let project = before.iter().find(|r| r["kind"] == "project").unwrap();
    let patch = root.path().join("review-test.json");
    std::fs::write(
        &patch,
        batch(
            json!([{"kind":"project","id":project["id"],"revision":project["revision"],
        "state":"Прекращён","evidence":evidence}]),
        ),
    )
    .unwrap();
    drop(lib);
    let import = std::process::Command::new(env!("CARGO_BIN_EXE_dreamlist"))
        .arg("cinema-review")
        .arg(root.path())
        .arg(&patch)
        .output()
        .unwrap();
    assert!(
        import.status.success(),
        "{}",
        String::from_utf8_lossy(&import.stderr)
    );
    let reopened = Library::open(root.path()).unwrap().cinema().unwrap();
    assert_eq!(reopened.announcement(&a), None);
    let persisted = rows();
    let project = persisted.iter().find(|r| r["kind"] == "project").unwrap();
    assert_eq!(project["state"], "Прекращён");
    assert_eq!(
        project["evidence"],
        json!({"source":"https://example.org/film","checked_at":"2026-12-10","published_at":null})
    );
}

#[test]
fn parallel_episodes_preserve_gaps_across_reopen_and_detach_with_work() {
    use dreamlist::storage::cinema::EpisodeLink;
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(dir.path()).unwrap();
    let old = lib.cinema().unwrap();
    let mut new = old.clone();
    let mut season = Title::new("Аниме".into());
    season.name = "Сезон".into();
    season.film = false;
    season.set_series_progress(10, Some(130));
    let mut special = Title::new("Аниме".into());
    special.name = "Спецвыпуск".into();
    special.film = false;
    special.set_series_progress(0, Some(3));
    assert!(special.toggle_episode(2));
    assert!(!special.toggle_episode(4));
    let (a, b) = (season.id, special.id);
    new.catalog.ids.extend([a, b]);
    new.titles.extend([(a, season), (b, special)]);
    assert!(new.catalog.links.add_work(a, "Сезон", b));
    let link = EpisodeLink {
        season: a,
        anchor: 10,
        source: b,
        episode: 2,
    };
    new.catalog.links.episodes.push(link);
    let mut invalid = new.clone();
    invalid.catalog.links.episodes.push(link);
    assert!(lib.save_cinema(&old, invalid, None).is_err());
    lib.save_cinema(&old, new, None).unwrap();
    drop(lib);
    let lib = Library::open_for_ui(dir.path()).unwrap();
    let mut data = lib.cinema().unwrap();
    assert_eq!(data.links().episodes, [link]);
    assert_eq!(data.titles[&a].seen, 10);
    let t = data.titles.get_mut(&b).unwrap();
    assert!(t.watched_episode(2));
    assert_eq!(t.next_episode(), Some(1));
    assert!(t.toggle_episode(1));
    assert_eq!(t.next_episode(), Some(3));
    assert!(t.toggle_episode(3));
    assert_eq!(t.next_episode(), None);
    assert!(t.toggle_episode(1));
    assert_eq!(t.next_episode(), Some(1));
    assert_eq!(t.seen, 2);
    let work = data.links().find(b).unwrap().1.id;
    assert!(data.catalog.links.unlink_work(a, work, "Спецвыпуск"));
    assert!(data.links().episodes.is_empty());
}

#[test]
fn sparse_episode_progress_matches_individual_marks() {
    let mut t = Title::new("Аниме".into());
    t.film = false;
    t.episodes = Some(130);
    let mut marks = [false; 130];
    let mut seed = 17u32;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let index = (seed % 130) as usize;
        marks[index] = !marks[index];
        assert!(t.toggle_episode(index as u32 + 1));
        assert_eq!(t.seen, marks.iter().filter(|&&v| v).count() as u32);
        assert_eq!(
            t.next_episode(),
            marks.iter().position(|v| !*v).map(|i| i as u32 + 1)
        );
        assert!(
            marks
                .iter()
                .enumerate()
                .all(|(i, &v)| t.watched_episode(i as u32 + 1) == v)
        );
    }
    t.set_series_progress(0, Some(130));
    assert!(t.toggle_episode(129));
    t.set_series_progress(1, Some(12));
    t.set_series_progress(1, Some(130));
    assert!(t.watched_episode(129));
    assert!(!t.watched_episode(1));
}

#[test]
fn manual_season_numbers_survive_reopen_without_changing_title_files() {
    use dreamlist::storage::cinema::SeasonNumber;
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(dir.path()).unwrap();
    let old = lib.cinema().unwrap();
    let mut t = Title::new("Аниме".into());
    t.name = "Часть".into();
    t.film = false;
    let id = t.id;
    let mut next = old.clone();
    next.titles.insert(id, t);
    next.catalog.ids.push(id);
    let old = lib.save_cinema(&old, next, None).unwrap();
    let file = dir
        .path()
        .join("titles")
        .join(id.to_string())
        .join("title.json");
    let before = std::fs::read(&file).unwrap();
    let mut next = old.clone();
    let number = SeasonNumber {
        season: 4u16.try_into().unwrap(),
        part: Some(2u16.try_into().unwrap()),
    };
    next.season_numbers.insert(id, number);
    lib.save_cinema(&old, next, None).unwrap();
    drop(lib);
    let lib = Library::open_for_ui(dir.path()).unwrap();
    let old = lib.cinema().unwrap();
    assert_eq!(old.season_numbers[&id], number);
    assert_eq!(before, std::fs::read(file).unwrap());
    let mut reset = old.clone();
    reset.season_numbers.clear();
    lib.save_cinema(&old, reset, None).unwrap();
    assert!(lib.cinema().unwrap().season_numbers.is_empty());
}

#[test]
fn unknown_total_appends_and_persists_without_declaring_a_final_episode() {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(dir.path()).unwrap();
    let old = lib.cinema().unwrap();
    let mut next = old.clone();
    let mut title = Title::new("Аниме".into());
    title.name = "Сериал в эфире".into();
    title.film = false;
    title.set_series_progress(10, None);
    assert!(title.toggle_episode(11));
    assert!(!title.toggle_episode(13));
    let id = title.id;
    next.catalog.ids.push(id);
    next.titles.insert(id, title);
    lib.save_cinema(&old, next, None).unwrap();
    drop(lib);
    let mut data = Library::open_for_ui(dir.path()).unwrap().cinema().unwrap();
    let t = data.titles.get_mut(&id).unwrap();
    assert_eq!((t.seen, t.episodes, t.next_episode()), (11, None, Some(12)));
    assert!(t.toggle_episode(4));
    assert!(t.watched_episode(11));
    assert!(t.toggle_episode(12));
    assert_eq!(t.next_episode(), Some(4));
    assert!(t.toggle_episode(4));
    assert_eq!((t.seen, t.episodes, t.next_episode()), (12, None, Some(13)));
}
