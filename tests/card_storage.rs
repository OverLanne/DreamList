// Serialize fork-based probes: child processes briefly inherit open lock descriptors before exec.
static PROCESS_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
use dreamlist::{domain::ids::CardId, storage::library::Library};
use std::fs;
const ID: &str = "10000000-0000-4000-8000-000000000001";
fn setup() -> (tempfile::TempDir, Library, CardId) {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::create(temp.path()).unwrap();
    let folder = temp.path().join(ID);
    fs::create_dir(&folder).unwrap();
    for name in [
        "card.json",
        "description.json",
        "description.txt",
        "note.txt",
    ] {
        fs::copy(format!("tests/fixtures/no_title/{name}"), folder.join(name)).unwrap();
    }
    (temp, library, ID.parse().unwrap())
}
#[test]
fn all_four_file_fingerprints_detect_external_edits() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    for name in [
        "card.json",
        "description.json",
        "description.txt",
        "note.txt",
    ] {
        let (temp, library, id) = setup();
        let snapshot = library.read_card(id).unwrap();
        assert_eq!(snapshot.card().manifest.title, None);
        library.check_unchanged(&snapshot).unwrap();
        let path = temp.path().join(ID).join(name);
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_slice(b" ");
        fs::write(&path, bytes).unwrap();
        assert!(library.check_unchanged(&snapshot).is_err(), "{name}");
    }
}
#[test]
fn mismatched_text_and_id_are_not_silently_repaired() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let (temp, library, id) = setup();
    let path = temp.path().join(ID).join("description.txt");
    fs::write(&path, "External text").unwrap();
    assert!(library.read_card(id).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "External text");
    let (temp, library, id) = setup();
    let path = temp.path().join(ID).join("card.json");
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    json["id"] = CardId::new().to_string().into();
    fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(library.read_card(id).is_err());
}
#[test]
fn cross_library_snapshot_and_symlink_are_rejected() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let (temp, library, id) = setup();
    let snapshot = library.read_card(id).unwrap();
    let (_other_temp, other, _) = setup();
    assert!(other.check_unchanged(&snapshot).is_err());
    let path = temp.path().join(ID).join("note.txt");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(temp.path().join("library.json"), &path).unwrap();
    assert!(library.read_card(id).is_err());
    assert!(library.check_unchanged(&snapshot).is_err());
}

fn new_tag() -> dreamlist::domain::model::Tag {
    dreamlist::domain::model::Tag {
        id: "20000000-0000-4000-8000-000000000001".parse().unwrap(),
        name: "Лес".into(),
        key: "лес".into(),
        color: None,
    }
}
#[test]
fn editing_preserves_identity_and_commits_tag_with_card() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    use dreamlist::domain::{model::DraftCard, rich_text::Document};
    let (_temp, mut library, id) = setup();
    let base = library.read_card(id).unwrap();
    let mut draft = DraftCard::from(base.card());
    draft.title = Some("  Название  ".into());
    draft.description = Document::from_plain("Новый сон 🌙\n\n");
    draft.note = "Заметка".into();
    draft.tags.push(new_tag().id);
    let saved = library.save_edit(&base, &draft, &[new_tag()]).unwrap();
    assert_eq!(
        saved.snapshot.card().manifest.number,
        base.card().manifest.number
    );
    assert_eq!(
        saved.snapshot.card().manifest.created_at,
        base.card().manifest.created_at
    );
    assert_eq!(saved.snapshot.card().manifest.revision.get(), 2);
    assert_eq!(
        saved.snapshot.card().manifest.title.as_deref(),
        Some("Название")
    );
    assert_eq!(library.catalog().tags, vec![new_tag()]);
    assert_eq!(library.read_card(id).unwrap().card(), saved.snapshot.card());
    assert!(library.save_edit(&base, &draft, &[]).is_err());
    library.check_unchanged(&saved.snapshot).unwrap();
}
#[test]
fn invalid_and_external_edits_leave_disk_and_draft_untouched() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    use dreamlist::domain::model::DraftCard;
    let (temp, mut library, id) = setup();
    let base = library.read_card(id).unwrap();
    let mut draft = DraftCard::from(base.card());
    draft.tags.push(new_tag().id);
    assert!(library.save_edit(&base, &draft, &[]).is_err());
    library.check_unchanged(&base).unwrap();
    fs::write(temp.path().join(ID).join("note.txt"), "External").unwrap();
    assert!(library.save_edit(&base, &draft, &[new_tag()]).is_err());
    assert!(library.catalog().tags.is_empty());
    assert_eq!(draft.tags, [new_tag().id]);
    assert_eq!(
        fs::read_to_string(temp.path().join(ID).join("note.txt")).unwrap(),
        "External"
    );
}
#[test]
fn edit_worker() {
    let Some(root) = std::env::var_os("DREAMLIST_EDIT_TEST_ROOT") else {
        return;
    };
    let mut library = Library::open(std::path::Path::new(&root)).unwrap();
    let base = library.read_card(ID.parse().unwrap()).unwrap();
    let mut draft = dreamlist::domain::model::DraftCard::from(base.card());
    draft.note = "Committed note".into();
    draft.tags.push(new_tag().id);
    let point = std::env::var("DREAMLIST_EDIT_TEST_POINT").unwrap();
    library
        .save_edit_with_hook(&base, &draft, &[new_tag()], |stage| {
            if stage == point {
                std::process::exit(77);
            }
        })
        .unwrap();
}
#[test]
fn card_and_new_tag_recover_as_one_revision() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    use std::process::{Command, Stdio};
    for point in [
        "prepare.4",
        "prepared",
        "apply.0",
        "apply.1",
        "apply.2",
        "apply.3",
        "apply.4",
        "committed",
        "cleanup.renamed",
    ] {
        let (temp, library, id) = setup();
        let original = library.read_card(id).unwrap();
        drop(library);
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "edit_worker"])
            .env("DREAMLIST_EDIT_TEST_ROOT", temp.path())
            .env("DREAMLIST_EDIT_TEST_POINT", point)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(77));
        let library = Library::open(temp.path()).unwrap();
        let card = library.read_card(id).unwrap();
        if ["committed", "cleanup.renamed"].contains(&point) {
            assert_eq!(card.card().note, "Committed note");
            assert_eq!(card.card().manifest.tags, [new_tag().id]);
            assert_eq!(library.catalog().tags, [new_tag()]);
        } else {
            assert_eq!(card.card(), original.card());
            assert!(library.catalog().tags.is_empty());
        }
    }
}

#[test]
fn external_write_during_backup_is_not_adopted_as_the_edit_base() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let (temp, mut library, id) = setup();
    let base = library.read_card(id).unwrap();
    let mut draft = dreamlist::domain::model::DraftCard::from(base.card());
    draft.note = "My draft".into();
    let note = temp.path().join(ID).join("note.txt");
    let result = library.save_edit_with_hook(&base, &draft, &[], |point| {
        if point == "prepare.0" {
            fs::write(&note, "External change").unwrap();
        }
    });
    assert!(result.is_err());
    assert!(library.read_card(id).is_err());
    assert_eq!(fs::read_to_string(&note).unwrap(), "External change");
    drop(library);
    let library = Library::open(temp.path()).unwrap();
    assert_eq!(
        library.read_card(id).unwrap().card().note,
        "External change"
    );
    assert_eq!(draft.note, "My draft");
}

#[test]
fn failed_write_blocks_reads_until_access_and_recovery_are_restored() {
    use std::os::unix::fs::PermissionsExt;
    let _process_test = PROCESS_TEST.lock().unwrap();
    let (temp, mut library, id) = setup();
    let base = library.read_card(id).unwrap();
    let mut draft = dreamlist::domain::model::DraftCard::from(base.card());
    draft.note = "Unsaved draft".into();
    let folder = temp.path().join(ID);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let saved = library.save_edit(&base, &draft, &[]);
    let read = library.read_card(id);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(saved.is_err());
    assert!(read.is_err());
    drop(library);
    let library = Library::open(temp.path()).unwrap();
    assert_eq!(library.read_card(id).unwrap().card(), base.card());
    assert_eq!(draft.note, "Unsaved draft");
}

#[test]
fn prepared_media_is_committed_once_and_originals_are_immutable() {
    use dreamlist::domain::model::{DraftCard, Media, MediaKind};
    let _process_test = PROCESS_TEST.lock().unwrap();
    let (temp, mut library, id) = setup();
    let base = library.read_card(id).unwrap();
    let mut draft = DraftCard::from(base.card());
    let media_id = dreamlist::domain::ids::MediaId::new();
    draft.media.push(Media {
        id: media_id,
        path: format!("media/{media_id}.png"),
        original_name: "PRIVATE_ORIGINAL_NAME".into(),
        kind: MediaKind::Photo,
        width: 1,
        height: 1,
        duration_ms: None,
    });
    let bytes = std::collections::HashMap::from([(media_id, b"prepared image fixture".to_vec())]);
    let saved = library.save_edit_media(&base, &draft, &[], &bytes).unwrap();
    assert!(saved.index_error.is_none());
    let path = temp.path().join(ID).join(&draft.media[0].path);
    assert_eq!(fs::read(&path).unwrap(), bytes[&media_id]);
    assert!(
        library
            .save_edit_media(&saved.snapshot, &draft, &[], &bytes)
            .is_err()
    );
    library.check_unchanged(&saved.snapshot).unwrap();
    let db = fs::read(temp.path().join(".dreamlist/index.sqlite")).unwrap();
    assert!(!db.windows(21).any(|w| w == b"PRIVATE_ORIGINAL_NAME"));
}
