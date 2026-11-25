use dreamlist::{
    app::card_session::CardSession,
    domain::{
        ids::TagId,
        model::{Tag, name_key},
    },
    storage::{catalog::CatalogEntry, library::Library},
};
use std::{collections::HashMap, fs};
#[test]
fn catalog_deletion_is_atomic_with_assignments_in_active_and_trash_cards() {
    for point in ["apply.0", "committed"] {
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::create(root.path()).unwrap();
        let tag = Tag {
            id: TagId::new(),
            name: "Лес".into(),
            key: name_key("Лес"),
            color: None,
        };
        let base = library.catalog().clone();
        let mut next = base.clone();
        next.tags.push(tag.clone());
        library.save_catalog(&base, next).unwrap();
        let tab = library.catalog().tabs[0].id;
        let mut cards = vec![];
        for i in 0..3 {
            let mut editor =
                CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), Some(tab));
            editor.draft_mut().unwrap().note = format!("Unchanged content {i}");
            editor.draft_mut().unwrap().tags.push(tag.id);
            editor.save(&mut library, &HashMap::new()).unwrap();
            cards.push(editor.saved().unwrap().clone());
        }
        let deleted = cards[2].manifest.id;
        fs::create_dir_all(root.path().join(".dreamlist/trash")).unwrap();
        fs::rename(
            root.path().join(deleted.to_string()),
            root.path().join(format!(".dreamlist/trash/{deleted}")),
        )
        .unwrap();
        let old_manifest = fs::read(
            root.path()
                .join(cards[0].manifest.id.to_string())
                .join("card.json"),
        )
        .unwrap();
        assert_eq!(
            library
                .catalog_assignment_count(CatalogEntry::Tag(tag.id))
                .unwrap(),
            3
        );
        let base = library.catalog().clone();
        let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            library
                .delete_catalog_entry_with_hook(&base, CatalogEntry::Tag(tag.id), |stage| {
                    if stage == point {
                        panic!("simulated interruption");
                    }
                })
                .unwrap();
        }));
        assert!(interrupted.is_err());
        drop(library);
        let mut library = Library::open(root.path()).unwrap();
        for (index, card) in cards.iter().enumerate() {
            let folder = if index == 2 {
                format!(".dreamlist/trash/{}", card.manifest.id)
            } else {
                card.manifest.id.to_string()
            };
            let manifest: dreamlist::domain::model::CardManifest = serde_json::from_slice(
                &fs::read(root.path().join(&folder).join("card.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(manifest.tags.is_empty(), point == "committed");
            assert_eq!(manifest.number, card.manifest.number);
            assert_eq!(
                fs::read_to_string(root.path().join(folder).join("note.txt")).unwrap(),
                card.note
            );
        }
        if point == "committed" {
            // An old backup cannot resurrect a globally removed assignment.
            fs::write(
                root.path()
                    .join(cards[0].manifest.id.to_string())
                    .join("card.json"),
                old_manifest,
            )
            .unwrap();
            assert!(
                library
                    .read_card(cards[0].manifest.id)
                    .unwrap()
                    .card()
                    .manifest
                    .tags
                    .is_empty()
            );
            assert!(library.rebuild_index().unwrap().diagnostics.is_empty());
        }
        let base = library.catalog().clone();
        library
            .delete_catalog_entry(&base, CatalogEntry::Tab(tab))
            .unwrap();
        for card in &cards[..2] {
            assert!(
                library
                    .read_card(card.manifest.id)
                    .unwrap()
                    .card()
                    .manifest
                    .tabs
                    .is_empty()
            );
        }
        assert!(library.catalog().deleted_tabs.contains(&tab));
    }
}

#[test]
fn explicit_catalog_commands_normalize_reject_duplicates_and_keep_identity() {
    use dreamlist::app::organization::{Command, apply};
    let root = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let snapshot = apply(
        &mut library,
        Command::Name {
            entry: None,
            tags: true,
            name: "  New   tag  ".into(),
        },
    )
    .unwrap();
    let tag = snapshot.catalog.tags[0].id;
    assert_eq!(snapshot.catalog.tags[0].name, "New tag");
    assert!(
        apply(
            &mut library,
            Command::Name {
                entry: None,
                tags: true,
                name: "new TAG".into()
            }
        )
        .is_err()
    );
    assert!(
        apply(
            &mut library,
            Command::Name {
                entry: None,
                tags: false,
                name: " ".into()
            }
        )
        .is_err()
    );
    let snapshot = apply(
        &mut library,
        Command::Name {
            entry: Some(CatalogEntry::Tag(tag)),
            tags: true,
            name: "Renamed".into(),
        },
    )
    .unwrap();
    assert_eq!(snapshot.catalog.tags[0].id, tag);
    let tab = snapshot.catalog.tabs[1].id;
    let snapshot = apply(&mut library, Command::Earlier(tab)).unwrap();
    assert_eq!(snapshot.catalog.tabs[0].id, tab);
    let snapshot = apply(&mut library, Command::Later(tab)).unwrap();
    assert_eq!(snapshot.catalog.tabs[1].id, tab);
    let snapshot = apply(&mut library, Command::Later(tab)).unwrap();
    assert_eq!(snapshot.catalog.tabs[1].id, tab);
    drop(library);
    let library = Library::open(root.path()).unwrap();
    assert_eq!(library.catalog(), &snapshot.catalog);
}
