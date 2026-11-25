use dreamlist::{app::card_session::CardSession, storage::library::Library};
use std::{collections::HashMap, fs};
#[test]
fn lost_access_never_creates_replacement_and_retry_rebuilds_after_file_repair() {
    let parent = tempfile::tempdir().unwrap();
    let path = parent.path().join("library");
    let moved = parent.path().join("temporarily-unavailable");
    let mut library = Library::create(&path).unwrap();
    let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    editor.draft_mut().unwrap().note = "Original".into();
    editor.save(&mut library, &HashMap::new()).unwrap();
    let id = editor.saved().unwrap().manifest.id;
    fs::rename(&path, &moved).unwrap();
    assert!(library.retry_access().is_err());
    assert!(!path.exists());
    fs::rename(moved, &path).unwrap();
    assert_eq!(library.retry_access().unwrap().indexed, 1);
    let note = path.join(id.to_string()).join("description.txt");
    fs::write(&note, "external conflict").unwrap();
    assert_eq!(library.retry_access().unwrap().diagnostics.len(), 1);
    assert!(library.indexed_card_ids().unwrap().is_empty());
    fs::write(note, "").unwrap();
    assert!(library.retry_access().unwrap().diagnostics.is_empty());
    assert_eq!(library.read_card(id).unwrap().card().note, "Original");
}
#[test]
fn newer_schema_refuses_refresh_without_rewriting_data_or_index() {
    let parent = tempfile::tempdir().unwrap();
    let mut library = Library::create(parent.path()).unwrap();
    let manifest = parent.path().join("library.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    value["version"] = 999.into();
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&manifest, &bytes).unwrap();
    let index = parent.path().join(".dreamlist/index.sqlite");
    let before = fs::read(&index).unwrap();
    assert!(library.retry_access().is_err());
    assert_eq!(fs::read(manifest).unwrap(), bytes);
    assert_eq!(fs::read(index).unwrap(), before);
}

#[test]
fn abandoned_import_cleanup_requires_ownership_and_preserves_unknown_files() {
    use dreamlist::app::import_staging::ImportJob;
    use std::sync::atomic::AtomicBool;
    for unknown in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let source = tempfile::tempdir().unwrap();
        let original = source.path().join("source.bin");
        fs::write(&original, b"original media").unwrap();
        let library = Library::create(root.path()).unwrap();
        let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
        let staged = job
            .copy_source(&original, &AtomicBool::new(false), |_, _| {})
            .unwrap()
            .path
            .clone();
        let directory = staged.parent().unwrap().to_owned();
        if unknown {
            fs::write(directory.join("unknown.txt"), b"preserve").unwrap();
        }
        std::mem::forget(job); // Simulated process exit before Drop; no source ownership is leaked.
        let foreign = root
            .path()
            .join(format!(".dreamlist/imports/{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("user.txt"), b"preserve").unwrap();
        drop(library);
        let library = Library::open(root.path()).unwrap();
        assert_eq!(directory.exists(), unknown);
        if unknown {
            assert!(staged.exists());
            assert_eq!(
                fs::read(directory.join("unknown.txt")).unwrap(),
                b"preserve"
            );
        }
        assert_eq!(fs::read(foreign.join("user.txt")).unwrap(), b"preserve");
        assert_eq!(fs::read(original).unwrap(), b"original media");
        assert!(
            library
                .diagnostics
                .iter()
                .any(|d| d.reason.contains("Очистка импорта отложена"))
        );
    }
}

#[test]
fn background_rescan_never_removes_an_active_import() {
    use dreamlist::app::import_staging::ImportJob;
    let root = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let photo = source.path().join("photo.bin");
    fs::write(&photo, b"pending original").unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
    let staged = job
        .copy_source(
            &photo,
            &std::sync::atomic::AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap()
        .path
        .clone();
    library.retry_access().unwrap();
    assert_eq!(fs::read(&staged).unwrap(), b"pending original");
    drop(job);
    assert!(!staged.exists());
    assert!(photo.exists());
}
