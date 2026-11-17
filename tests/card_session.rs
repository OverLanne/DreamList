use dreamlist::{
    app::card_session::CardSession,
    domain::{
        ids::TagId,
        model::{Tag, name_key},
        rich_text::Document,
    },
    storage::library::Library,
};
use std::collections::HashMap;
fn date() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::DateTime::parse_from_rfc3339("2026-11-17T23:30:00+03:00").unwrap()
}
#[test]
fn new_card_cancel_save_reopen_and_read_only_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::create(tmp.path()).unwrap();
    let tab = library.catalog().tabs[0].id;
    let mut session = CardSession::new(date(), Some(tab));
    assert!(session.saved().is_none());
    assert!(!session.dirty());
    assert_eq!(session.draft().unwrap().tabs, [tab]);
    assert!(session.save(&mut library, &HashMap::new()).is_err());
    assert!(session.editing());
    assert_eq!(library.manifest().next_number.get(), 1);
    session.draft_mut().unwrap().description = Document::from_plain("Сон 🌙 без названия");
    session.draft_mut().unwrap().note = "Отдельное замечание".into();
    session.save(&mut library, &HashMap::new()).unwrap();
    let saved = session.saved().unwrap().clone();
    assert_eq!(saved.manifest.number.get(), 1);
    assert_eq!(saved.manifest.title, None);
    assert!(!session.editing());
    assert!(session.draft_mut().is_err());
    assert!(session.save(&mut library, &HashMap::new()).is_err());
    session.begin_edit();
    session.draft_mut().unwrap().note = "Изменение".into();
    assert!(session.dirty());
    session.draft_mut().unwrap().note.clone_from(&saved.note);
    assert!(!session.dirty());
    session.draft_mut().unwrap().description = Document::from_plain("Отменить");
    assert!(!session.cancel());
    assert_eq!(session.saved().unwrap(), &saved);
    drop(library);
    let library = Library::open(tmp.path()).unwrap();
    let reopened = CardSession::open(&library, saved.manifest.id).unwrap();
    assert_eq!(reopened.saved().unwrap(), &saved);
    let mut cancelled = CardSession::new(date(), None);
    cancelled.draft_mut().unwrap().note = "Не сохранять".into();
    assert!(cancelled.cancel());
    assert!(cancelled.draft().is_none());
    assert_eq!(library.indexed_card_ids().unwrap().len(), 1);
}
#[test]
fn pending_tag_name_conflicts_reuse_catalog_id_at_commit() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::create(tmp.path()).unwrap();
    let mut session = CardSession::new(date(), None);
    session.draft_mut().unwrap().note = "Сон".into();
    let staged = session
        .add_tag("  Лунный   свет ", library.catalog())
        .unwrap();
    assert!(library.catalog().tags.is_empty());
    let base = library.catalog().clone();
    let mut next = base.clone();
    let existing = TagId::new();
    next.tags.push(Tag {
        id: existing,
        name: "лунный свет".into(),
        key: name_key("лунный свет"),
        color: None,
    });
    library.save_catalog(&base, next).unwrap();
    assert_ne!(staged, existing);
    session.save(&mut library, &HashMap::new()).unwrap();
    assert_eq!(session.saved().unwrap().manifest.tags, [existing]);
    assert_eq!(library.catalog().tags.len(), 1);
}
#[test]
fn invalid_dates_and_external_conflicts_preserve_draft() {
    let tmp = tempfile::tempdir().unwrap();
    let mut library = Library::create(tmp.path()).unwrap();
    let mut session = CardSession::new(date(), None);
    session.draft_mut().unwrap().note = "Исходное".into();
    assert!(session.set_date("2026-02-30T10:00:00+03:00").is_err());
    assert!(session.set_date("2026-11-17T10:00:00").is_err());
    assert_eq!(session.draft().unwrap().dream_at, date());
    session.set_date("2026-11-17T18:30:00-02:00").unwrap();
    assert_eq!(
        session.draft().unwrap().dream_at.timestamp(),
        date().timestamp()
    );
    session.save(&mut library, &HashMap::new()).unwrap();
    let id = session.saved().unwrap().manifest.id;
    session.begin_edit();
    session.draft_mut().unwrap().note = "Черновик".into();
    std::fs::write(tmp.path().join(id.to_string()).join("note.txt"), "Внешнее").unwrap();
    assert!(session.save(&mut library, &HashMap::new()).is_err());
    assert_eq!(session.draft().unwrap().note, "Черновик");
    assert!(session.dirty());
    assert_eq!(
        std::fs::read_to_string(tmp.path().join(id.to_string()).join("note.txt")).unwrap(),
        "Внешнее"
    );
}
