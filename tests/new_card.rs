use dreamlist::{domain::model::DraftCard, storage::library::Library};
use std::{
    collections::HashMap,
    process::{Command, Stdio},
};
const ID: &str = "10000000-0000-4000-8000-000000000009";
fn draft() -> DraftCard {
    let mut draft = DraftCard::new("2026-11-17T08:00:00+03:00".parse().unwrap());
    draft.id = ID.parse().unwrap();
    draft.note = "Новый сон 🌙".into();
    draft
}
#[test]
fn new_worker() {
    let Some(root) = std::env::var_os("DREAMLIST_NEW_ROOT") else {
        return;
    };
    let point = std::env::var("DREAMLIST_NEW_POINT").unwrap();
    let mut library = Library::open(std::path::Path::new(&root)).unwrap();
    library
        .save_new_with_hook(&draft(), &[], &HashMap::new(), |stage| {
            if stage == point {
                std::process::exit(77);
            }
        })
        .unwrap();
}
#[test]
fn publish_recovery_and_reserved_number_survive_each_crash() {
    for point in [
        "prepare.0",
        "prepare.3",
        "bundle.0",
        "bundle.1",
        "bundle.2",
        "bundle.3",
        "bundle.ready",
        "prepared",
        "card.published",
        "committed",
        "cleanup.renamed",
    ] {
        let temp = tempfile::tempdir().unwrap();
        drop(Library::create(temp.path()).unwrap());
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "new_worker"])
            .env("DREAMLIST_NEW_ROOT", temp.path())
            .env("DREAMLIST_NEW_POINT", point)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(77), "{point}");
        let mut library = Library::open(temp.path()).unwrap();
        let committed = ["committed", "cleanup.renamed"].contains(&point);
        assert!(library.index_error.is_none());
        let db = rusqlite::Connection::open(temp.path().join(".dreamlist/index.sqlite")).unwrap();
        let count: i64 = db
            .query_row("SELECT count(*) FROM cards", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, i64::from(committed));
        drop(db);
        assert_eq!(temp.path().join(ID).exists(), committed, "{point}");
        if committed {
            assert_eq!(
                library.read_card(ID.parse().unwrap()).unwrap().card().note,
                draft().note
            );
        }
        assert_eq!(library.reserve_number().unwrap().get(), 2);
        if !committed {
            let saved = library.save_new(&draft(), &[], &HashMap::new()).unwrap();
            assert_eq!(saved.snapshot.card().manifest.number.get(), 3);
        }
    }
}
