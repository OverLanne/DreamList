use dreamlist::{
    app::card_session::CardSession,
    domain::rich_text::Document,
    storage::{library::Library, notes::Note, settings::SettingsStore},
};

#[test]
fn legacy_note_survives_reopen_and_stale_writes_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let mut library = Library::create(directory.path()).unwrap();
    let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    editor.draft_mut().unwrap().note = "Legacy note".into();
    editor.save(&mut library, &Default::default()).unwrap();
    let card = editor.saved().unwrap().manifest.id;
    let original = library.read_notes(card).unwrap();
    let mut changed = original.clone();
    changed.items.push(Note {
        id: uuid::Uuid::new_v4(),
        document: Document::from_plain("New note"),
    });
    library.save_notes(card, changed).unwrap();
    assert!(library.save_notes(card, original).is_err());
    drop(library);
    let library = Library::open(directory.path()).unwrap();
    let notes = library.read_notes(card).unwrap();
    assert_eq!(notes.items.len(), 2);
    assert_eq!(notes.items[0].document.plain(), "Legacy note");
    assert_eq!(notes.items[1].document.plain(), "New note");
    assert_eq!(library.read_card(card).unwrap().card().note, "Legacy note");
}

#[test]
fn appearance_persists_without_changing_existing_preferences() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::open(directory.path()).unwrap();
    let before = store.load().unwrap();
    assert!(!store.light_theme().unwrap());
    store.save_light_theme(true).unwrap();
    drop(store);
    let store = SettingsStore::open(directory.path()).unwrap();
    assert!(store.light_theme().unwrap());
    assert_eq!(store.load().unwrap(), before);
}

#[test]
fn tables_survive_reopening_both_note_editors() {
    use dreamlist::domain::rich_text::{Block, plain_span};
    let directory = tempfile::tempdir().unwrap();
    let mut library = Library::create(directory.path()).unwrap();
    let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    let mut doc = Document::default();
    doc.blocks.insert(
        0,
        Block::Table {
            columns: 2,
            cells: vec![vec![]; 6],
        },
    );
    editor.draft_mut().unwrap().description = doc.clone();
    editor.save(&mut library, &Default::default()).unwrap();
    let card = editor.saved().unwrap().manifest.id;
    let mut notes = library.read_notes(card).unwrap();
    let mut filled = doc.clone();
    if let Block::Table { cells, .. } = &mut filled.blocks[0] {
        cells[5].push(plain_span("Ячейка 🌙"));
    }
    notes.items.push(Note {
        id: uuid::Uuid::new_v4(),
        document: filled.clone(),
    });
    library.save_notes(card, notes).unwrap();
    drop(library);
    let reopened = Library::open(directory.path()).unwrap();
    assert_eq!(reopened.read_card(card).unwrap().card().description, doc);
    assert_eq!(reopened.read_notes(card).unwrap().items[0].document, filled);
}
