use dreamlist::{
    app::card_session::CardSession,
    domain::ids::CardId,
    storage::{library::Library, trash::Action},
};
use std::{collections::HashMap, fs};
fn seed(library: &mut Library, note: &str) -> CardId {
    let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    editor.draft_mut().unwrap().note = note.into();
    editor.save(library, &HashMap::new()).unwrap();
    editor.saved().unwrap().manifest.id
}
#[test]
fn moves_recover_and_purge_removes_links_without_reusing_numbers() {
    for action in [Action::Trash, Action::Restore, Action::Purge] {
        let stages = if action == Action::Purge {
            &["intent", "renamed", "unlinked", "retired"][..]
        } else {
            &["intent", "renamed", "retired"][..]
        };
        for &stage in stages {
            let root = tempfile::tempdir().unwrap();
            let mut library = Library::create(root.path()).unwrap();
            let a = seed(&mut library, "A");
            let b = seed(&mut library, "B content");
            let base = library.read_card(a).unwrap();
            let mut draft = dreamlist::domain::model::DraftCard::from(base.card());
            draft.outgoing.push(b);
            library.save_edit(&base, &draft, &[]).unwrap();
            let before = library.read_card(b).unwrap().card().clone();
            if action != Action::Trash {
                library.move_card(b, Action::Trash).unwrap();
            }
            let interruption = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                library
                    .move_card_with_hook(b, action, |point| {
                        if point == stage {
                            panic!("simulated crash");
                        }
                    })
                    .unwrap();
            }));
            assert!(interruption.is_err());
            drop(library);
            let mut library = Library::open(root.path()).unwrap();
            assert_eq!(
                library.read_card(a).unwrap().card().manifest.outgoing,
                if action == Action::Purge {
                    vec![]
                } else {
                    vec![b]
                }
            );
            match action {
                Action::Trash => {
                    assert!(library.read_card(b).is_err());
                    assert!(dreamlist::storage::trash::deleted_at(root.path(), b).is_some());
                    assert_eq!(library.trash_cards().unwrap(), vec![before.clone()]);
                }
                Action::Restore => {
                    assert_eq!(library.read_card(b).unwrap().card(), &before);
                    assert!(library.trash_cards().unwrap().is_empty());
                }
                Action::Purge => {
                    assert!(!root.path().join(b.to_string()).exists());
                    assert!(library.trash_cards().unwrap().is_empty());
                    assert!(!root.path().join(format!(".dreamlist/purge/{b}")).exists());
                }
            }
            assert!(library.reserve_number().unwrap() > before.manifest.number);
        }
    }
}
#[test]
fn restore_refuses_occupied_target_and_number_without_overwriting_either_card() {
    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let a = seed(&mut library, "Keep A");
    let b = seed(&mut library, "Keep B");
    let before = library.read_card(b).unwrap().card().clone();
    library.move_card(b, Action::Trash).unwrap();
    let target = root.path().join(b.to_string());
    fs::create_dir(&target).unwrap();
    fs::write(target.join("unrelated"), b"preserve").unwrap();
    assert!(library.move_card(b, Action::Restore).is_err());
    assert_eq!(fs::read(target.join("unrelated")).unwrap(), b"preserve");
    fs::remove_dir_all(target).unwrap();
    let path = root.path().join(a.to_string()).join("card.json");
    let mut manifest = library.read_card(a).unwrap().card().manifest.clone();
    manifest.number = before.manifest.number;
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(library.move_card(b, Action::Restore).is_err());
    assert_eq!(library.trash_cards().unwrap(), vec![before.clone()]);
    assert_eq!(
        fs::read_to_string(root.path().join(a.to_string()).join("note.txt")).unwrap(),
        "Keep A"
    );
}

#[test]
fn destination_created_after_intent_is_preserved_and_recovery_requires_conflict_resolution() {
    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let id = seed(&mut library, "Original");
    let destination = root.path().join(format!(".dreamlist/trash/{id}"));
    assert!(
        library
            .move_card_with_hook(id, Action::Trash, |point| {
                if point == "intent" {
                    fs::create_dir_all(&destination).unwrap();
                }
            })
            .is_err()
    );
    assert!(destination.is_dir());
    assert!(root.path().join(id.to_string()).is_dir());
    assert!(
        library.read_card(id).is_err(),
        "pending intent blocks stale reads"
    );
    drop(library);
    assert!(Library::open(root.path()).is_err());
    fs::remove_dir(destination).unwrap(); // owned empty conflict fixture, no user data
    let library = Library::open(root.path()).unwrap();
    assert_eq!(library.trash_cards().unwrap()[0].note, "Original");
}

#[test]
fn bulk_purge_preserves_active_cards_and_reports_partial_failure() {
    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let active = seed(&mut library, "Active");
    let first = seed(&mut library, "First");
    let last = seed(&mut library, "Last");
    for id in [first, last] {
        library.move_card(id, Action::Trash).unwrap();
    }
    assert!(library.purge_cards(&[first, CardId::new(), last]).is_some());
    assert_eq!(library.trash_cards().unwrap()[0].manifest.id, last);
    assert_eq!(library.indexed_card_ids().unwrap(), vec![active]);
    assert!(library.purge_cards(&[last]).is_none());
    assert!(library.trash_cards().unwrap().is_empty());
    assert_eq!(library.read_card(active).unwrap().card().note, "Active");
}

#[test]
fn purge_unlinks_cards_still_in_trash_before_restoring_them() {
    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let a = seed(&mut library, "A");
    let b = seed(&mut library, "B");
    let kept = seed(&mut library, "Kept");
    let base = library.read_card(a).unwrap();
    let mut draft = dreamlist::domain::model::DraftCard::from(base.card());
    draft.outgoing = vec![b, kept];
    library.save_edit(&base, &draft, &[]).unwrap();
    library.move_card(a, Action::Trash).unwrap();
    library.move_card(b, Action::Trash).unwrap();
    assert!(
        library
            .trash_cards()
            .unwrap()
            .iter()
            .any(|card| card.manifest.id == a && card.manifest.outgoing == vec![b, kept])
    );
    library.move_card(b, Action::Purge).unwrap();
    library.move_card(a, Action::Restore).unwrap();
    assert_eq!(
        library.read_card(a).unwrap().card().manifest.outgoing,
        vec![kept]
    );
}
