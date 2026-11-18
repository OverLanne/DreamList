use dreamlist::storage::transaction::{self, WriteFile};
use std::{fs, process::Command};
const CARD: &str = "10000000-0000-4000-8000-000000000001";
fn files(value: &str) -> Vec<WriteFile> {
    [
        "card.json",
        "description.json",
        "description.txt",
        "note.txt",
    ]
    .into_iter()
    .map(|name| WriteFile {
        path: format!("{CARD}/{name}"),
        bytes: format!("{name}: {value} 🌙").into_bytes(),
    })
    .collect()
}
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix("DreamList проверка ")
        .tempdir()
        .unwrap();
    fs::create_dir(dir.path().join(".dreamlist")).unwrap();
    transaction::commit(dir.path(), files("old"), |_| {}).unwrap();
    dir
}
fn assert_content(root: &std::path::Path, value: &str) {
    for file in files(value) {
        assert_eq!(fs::read(root.join(file.path)).unwrap(), file.bytes);
    }
}
fn worker(root: &std::path::Path, mode: &str, point: &str) -> std::process::ExitStatus {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_worker", "--nocapture"])
        .env("DREAMLIST_TEST_ROOT", root)
        .env("DREAMLIST_TEST_MODE", mode)
        .env("DREAMLIST_TEST_POINT", point)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
}
#[test]
fn crash_worker() {
    let Some(root) = std::env::var_os("DREAMLIST_TEST_ROOT") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let point = std::env::var("DREAMLIST_TEST_POINT").unwrap();
    let hook = |stage: &str| {
        if stage == point {
            std::process::exit(77)
        }
    };
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".dreamlist/lock"))
        .unwrap();
    lock.try_lock().unwrap();
    if std::env::var("DREAMLIST_TEST_MODE").unwrap() == "recover" {
        transaction::recover(&root, hook).unwrap();
    } else {
        transaction::commit(&root, files("new"), hook).unwrap();
    }
}
#[test]
fn crash_at_every_phase_preserves_one_complete_revision() {
    for point in [
        "prepare.0",
        "prepare.1",
        "prepare.2",
        "prepare.3",
        "prepared",
        "apply.0.ready",
        "apply.0.renamed",
        "apply.0",
        "apply.1",
        "apply.2",
        "apply.3",
        "committed",
        "cleanup.renamed",
        "retired",
    ] {
        let dir = fixture();
        assert_eq!(
            worker(dir.path(), "commit", point).code(),
            Some(77),
            "{point}"
        );
        transaction::recover(dir.path(), |_| {}).unwrap();
        transaction::recover(dir.path(), |_| {}).unwrap();
        assert_content(
            dir.path(),
            if ["committed", "cleanup.renamed", "retired"].contains(&point) {
                "new"
            } else {
                "old"
            },
        );
    }
}
#[test]
fn recovery_itself_can_be_interrupted_and_repeated() {
    for point in [
        "recover.0.ready",
        "recover.0.renamed",
        "recover.0",
        "recover.1",
        "recover.2",
        "recover.3",
        "cleanup.renamed",
    ] {
        let dir = fixture();
        assert_eq!(worker(dir.path(), "commit", "apply.3").code(), Some(77));
        assert_eq!(worker(dir.path(), "recover", point).code(), Some(77));
        transaction::recover(dir.path(), |_| {}).unwrap();
        assert_content(dir.path(), "old");
    }
}
#[test]
fn damaged_backup_prevents_any_rollback_write() {
    let dir = fixture();
    worker(dir.path(), "commit", "apply.3");
    let journal = fs::read_dir(dir.path().join(".dreamlist/staging"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(journal.join("old-3"), b"damaged").unwrap();
    assert!(transaction::recover(dir.path(), |_| {}).is_err());
    assert_content(dir.path(), "new");
    assert!(journal.exists());
}
#[test]
fn pending_journal_blocks_new_transactions() {
    let dir = fixture();
    worker(dir.path(), "commit", "apply.0");
    assert!(transaction::commit(dir.path(), files("third"), |_| {}).is_err());
    transaction::recover(dir.path(), |_| {}).unwrap();
    assert_content(dir.path(), "old");
}
#[test]
fn symlink_and_parent_traversal_never_write_outside_library() {
    let dir = fixture();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("note.txt"), b"private").unwrap();
    let path = dir.path().join(CARD).join("note.txt");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(outside.path().join("note.txt"), &path).unwrap();
    assert!(transaction::commit(dir.path(), files("new"), |_| {}).is_err());
    assert_eq!(
        fs::read(outside.path().join("note.txt")).unwrap(),
        b"private"
    );
    assert!(transaction::checked_path(dir.path(), "../outside").is_err());
}
#[test]
fn new_file_rollback_removes_partial_content() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".dreamlist")).unwrap();
    worker(dir.path(), "commit", "apply.1");
    transaction::recover(dir.path(), |_| {}).unwrap();
    assert!(!dir.path().join(CARD).join("card.json").exists());
}

#[test]
fn unknown_files_in_unprepared_or_retired_staging_are_never_cleaned_automatically() {
    for prefix in ["", "done-"] {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join(format!(
            ".dreamlist/staging/{prefix}{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("unknown-user-file.txt"), b"preserve").unwrap();
        assert!(dreamlist::storage::transaction::recover(root.path(), |_| {}).is_err());
        assert_eq!(
            std::fs::read(folder.join("unknown-user-file.txt")).unwrap(),
            b"preserve"
        );
    }
}

#[test]
fn replaced_library_root_is_not_followed_through_a_symlink() {
    let parent = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = parent.path().join("library");
    std::os::unix::fs::symlink(outside.path(), &root).unwrap();
    std::fs::write(outside.path().join("note.txt"), b"preserve").unwrap();
    assert!(dreamlist::storage::transaction::checked_path(&root, "note.txt").is_err());
    assert_eq!(
        std::fs::read(outside.path().join("note.txt")).unwrap(),
        b"preserve"
    );
}
