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
