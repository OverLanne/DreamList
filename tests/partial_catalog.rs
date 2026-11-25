use dreamlist::{
    app::{search_index::Query, session::Session},
    domain::{
        ids::{CardId, CardNumber},
        model::CardManifest,
        rich_text::Document,
    },
    storage::{
        library::Library,
        settings::{Settings, SettingsStore},
    },
};
use std::fs;
fn card(root: &std::path::Path, number: u64, text: &str) -> CardId {
    let mut manifest: CardManifest =
        serde_json::from_str(include_str!("fixtures/no_title/card.json")).unwrap();
    manifest.id = CardId::new();
    manifest.number = CardNumber::new(number).unwrap();
    let folder = root.join(manifest.id.to_string());
    fs::create_dir(&folder).unwrap();
    let document = Document::from_plain(text);
    fs::write(
        folder.join("card.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    fs::write(
        folder.join("description.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();
    fs::write(folder.join("description.txt"), document.plain()).unwrap();
    fs::write(folder.join("note.txt"), "").unwrap();
    manifest.id
}
#[test]
fn first_page_is_explicitly_partial_and_full_scan_reconciles_external_add_remove_and_damage() {
    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    for i in 1..=100 {
        card(root.path(), i, "Initial content");
    }
    assert_eq!(library.rebuild_index().unwrap().indexed, 100);
    let ids = library.indexed_card_ids().unwrap();
    fs::remove_dir_all(root.path().join(ids[0].to_string())).unwrap();
    fs::write(
        root.path()
            .join(ids[99].to_string())
            .join("description.txt"),
        "external conflicting text",
    )
    .unwrap();
    let added = card(root.path(), 101, "Найдено в фоне 🌙");
    drop(library);
    SettingsStore::open(settings.path())
        .unwrap()
        .save(&Settings {
            library_path: Some(root.path().to_owned()),
            reduce_motion: false,
        })
        .unwrap();
    let first = Session::boot_state(settings.path())
        .unwrap()
        .session
        .unwrap()
        .unwrap();
    assert!(first.partial);
    assert_eq!(first.total_hint, 100);
    assert_eq!(first.cards.len(), 63);
    assert!(!first.cards.iter().any(|c| c.manifest.id == added));
    let complete = Session::finish_scan(first).unwrap();
    assert!(!complete.partial);
    assert_eq!(complete.cards.len(), 99);
    assert!(
        complete
            .search_index
            .matches(added, &Query::parse("найдено в фоне"))
    );
    assert_eq!(complete.diagnostics.len(), 1);
    assert!(
        complete
            .cards
            .iter()
            .all(|c| c.manifest.id != ids[0] && c.manifest.id != ids[99])
    );
    assert_eq!(
        fs::read_to_string(
            root.path()
                .join("notes")
                .join(ids[99].to_string())
                .join("description.txt")
        )
        .unwrap(),
        "external conflicting text"
    );
}
