use dreamlist::{domain::model::DraftCard, storage::library::Library};
use rusqlite::Connection;
use std::{collections::HashMap, fs};
fn draft() -> DraftCard {
    let mut draft = DraftCard::new("2026-11-17T08:00:00+03:00".parse().unwrap());
    draft.title = Some("PRIVATE_TITLE_SENTINEL".into());
    draft.note = "PRIVATE_NOTE_SENTINEL".into();
    draft
}
#[test]
fn projection_contains_only_metadata_and_updates_incrementally() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let saved = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    assert!(saved.index_error.is_none());
    let db = Connection::open(temp.path().join(".dreamlist/index.sqlite")).unwrap();
    let columns: Vec<String> = db
        .prepare("PRAGMA table_info(cards)")
        .unwrap()
        .query_map([], |r| r.get(1))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        columns,
        [
            "id",
            "number",
            "relative_path",
            "revision",
            "dream_at",
            "created_at",
            "updated_at",
            "photos",
            "videos",
            "deleted"
        ]
    );
    let mut edited = DraftCard::from(saved.snapshot.card());
    edited.note = "Another secret".into();
    assert!(
        library
            .save_edit(&saved.snapshot, &edited, &[])
            .unwrap()
            .index_error
            .is_none()
    );
    let revision: String = db
        .query_row("SELECT revision FROM cards", [], |r| r.get(0))
        .unwrap();
    assert_eq!(revision, "2");
    drop(db);
    let bytes = fs::read(temp.path().join(".dreamlist/index.sqlite")).unwrap();
    for forbidden in [
        "PRIVATE_TITLE_SENTINEL",
        "PRIVATE_NOTE_SENTINEL",
        "Another secret",
    ] {
        assert!(
            !bytes
                .windows(forbidden.len())
                .any(|w| w == forbidden.as_bytes())
        );
    }
}
#[test]
fn index_failure_does_not_undo_file_commit_and_reopen_repairs_it() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let path = temp.path().join(".dreamlist/index.sqlite");
    fs::write(&path, "damaged database").unwrap();
    let saved = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    assert!(saved.index_error.is_some());
    let id = saved.snapshot.card().manifest.id;
    assert_eq!(library.read_card(id).unwrap().card(), saved.snapshot.card());
    drop(library);
    let library = Library::open(temp.path()).unwrap();
    assert!(library.index_error.is_none());
    let backups: Vec<_> = fs::read_dir(temp.path().join(".dreamlist"))
        .unwrap()
        .filter_map(|e| {
            let e = e.unwrap();
            e.file_name()
                .to_string_lossy()
                .starts_with("index-damaged-")
                .then_some(e.path())
        })
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read(&backups[0]).unwrap(), b"damaged database");
    drop(library);
    fs::remove_file(path).unwrap();
    assert!(Library::open(temp.path()).unwrap().index_error.is_none());
}
#[test]
fn duplicate_numbers_are_reported_and_never_renumbered() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let first = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    let second = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    let path = temp
        .path()
        .join(second.snapshot.card().manifest.id.to_string())
        .join("card.json");
    let mut manifest = second.snapshot.card().manifest.clone();
    manifest.number = first.snapshot.card().manifest.number;
    let bytes = serde_json::to_vec(&manifest).unwrap();
    fs::write(&path, &bytes).unwrap();
    let report = library.rebuild_index().unwrap();
    assert_eq!(report.indexed, 0);
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(fs::read(path).unwrap(), bytes);
}
#[test]
fn future_index_schema_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let path = temp.path().join(".dreamlist/index.sqlite");
    Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA user_version=99")
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    assert!(library.rebuild_index().is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn stale_sqlite_sidecars_are_preserved_before_rebuild() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let sidecar = temp.path().join(".dreamlist/index.sqlite-journal");
    std::fs::write(&sidecar, b"interrupted index journal").unwrap();
    library.rebuild_index().unwrap();
    assert!(!sidecar.exists());
    assert!(
        std::fs::read_dir(temp.path().join(".dreamlist"))
            .unwrap()
            .any(|entry| {
                let path = entry.unwrap().path();
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("index-damaged-")
                    && std::fs::read(path).unwrap() == b"interrupted index journal"
            })
    );
}

#[test]
fn incremental_failure_leaves_dirty_index_and_committed_content() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let saved = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    let path = temp.path().join(".dreamlist/index.sqlite");
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TRIGGER fail_index BEFORE INSERT ON cards BEGIN SELECT RAISE(FAIL, 'injected index failure'); END;").unwrap();
    let mut draft = DraftCard::from(saved.snapshot.card());
    draft.note = "Committed despite index error".into();
    let result = library.save_edit(&saved.snapshot, &draft, &[]).unwrap();
    assert!(result.index_error.is_some());
    assert_eq!(library.read_card(draft.id).unwrap().card().note, draft.note);
    assert_eq!(
        db.query_row("SELECT dirty FROM index_state", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    drop(db);
    drop(library);
    assert!(Library::open(temp.path()).unwrap().index_error.is_none());
}

#[test]
fn unknown_assignments_and_corrupt_content_are_diagnosed() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let first = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    let second = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
    let folder = temp
        .path()
        .join(first.snapshot.card().manifest.id.to_string());
    let mut manifest = first.snapshot.card().manifest.clone();
    manifest.tags.push(dreamlist::domain::ids::TagId::new());
    fs::write(
        folder.join("card.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let broken = temp
        .path()
        .join(second.snapshot.card().manifest.id.to_string())
        .join("description.json");
    fs::write(&broken, b"broken json").unwrap();
    let report = library.rebuild_index().unwrap();
    assert_eq!(report.indexed, 0);
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(fs::read(broken).unwrap(), b"broken json");
}
