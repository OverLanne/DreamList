// Serialize fork-based probes: child processes briefly inherit open lock descriptors before exec.
static PROCESS_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
use dreamlist::storage::library::Library;
use std::fs;
#[test]
fn creation_defaults_persist_and_os_lock_is_released() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Сны 🌙 с пробелами");
    let library = Library::create(&root).unwrap();
    let id = library.manifest().id;
    let tabs = library.catalog().tabs.clone();
    assert_eq!(
        tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["Обитель", "Азатти"]
    );
    assert!(Library::open(&root).is_err());
    drop(library);
    let reopened = Library::open(&root).unwrap();
    assert_eq!(reopened.manifest().id, id);
    assert_eq!(reopened.catalog().tabs, tabs);
    drop(reopened);
    assert!(Library::create(&root).is_err());
    assert_eq!(Library::open(&root).unwrap().manifest().id, id);
}
#[test]
fn opening_never_recreates_missing_or_unknown_catalog() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    drop(Library::create(temp.path()).unwrap());
    let path = temp.path().join(".dreamlist/catalog.json");
    let original = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(Library::open(temp.path()).is_err());
    assert!(!path.exists());
    let mut unknown: serde_json::Value = serde_json::from_slice(&original).unwrap();
    unknown["version"] = 999.into();
    let bytes = serde_json::to_vec(&unknown).unwrap();
    fs::write(&path, &bytes).unwrap();
    assert!(Library::open(temp.path()).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}
#[test]
fn unrelated_directory_and_service_symlink_are_rejected() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    assert!(Library::open(temp.path()).is_err());
    assert!(!temp.path().join(".dreamlist").exists());
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), temp.path().join(".dreamlist")).unwrap();
    assert!(Library::create(temp.path()).is_err());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

fn child(root: &std::path::Path, mode: &str) -> std::process::ExitStatus {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "library_worker"])
        .env("DREAMLIST_LIBRARY_TEST_ROOT", root)
        .env("DREAMLIST_LIBRARY_TEST_MODE", mode)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap()
}
#[test]
fn library_worker() {
    let Some(root) = std::env::var_os("DREAMLIST_LIBRARY_TEST_ROOT") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let mode = std::env::var("DREAMLIST_LIBRARY_TEST_MODE").unwrap();
    if mode == "locked" {
        assert!(Library::open(&root).is_err());
        return;
    }
    let library = Library::open(&root).unwrap();
    if mode == "crash" {
        std::process::exit(77);
    }
    let mut catalog = library.catalog().clone();
    catalog.tabs.clear();
    dreamlist::storage::transaction::commit(
        &root,
        vec![dreamlist::storage::transaction::WriteFile {
            path: ".dreamlist/catalog.json".into(),
            bytes: serde_json::to_vec(&catalog).unwrap(),
        }],
        |point| {
            if point == "apply.0" {
                std::process::exit(77);
            }
        },
    )
    .unwrap();
}
#[test]
fn process_lock_and_recovery_precede_published_catalog() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let library = Library::create(temp.path()).unwrap();
    let original = library.catalog().clone();
    assert!(child(temp.path(), "locked").success());
    drop(library);
    assert_eq!(child(temp.path(), "crash").code(), Some(77));
    // Abrupt exit releases the OS lock even though its file still exists.
    drop(Library::open(temp.path()).unwrap());
    assert_eq!(child(temp.path(), "partial").code(), Some(77));
    let reopened = Library::open(temp.path()).unwrap();
    assert_eq!(reopened.catalog(), &original);
}

#[test]
fn recovery_without_write_access_is_unavailable_not_a_partial_library() {
    use std::os::unix::fs::PermissionsExt;
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    drop(Library::create(temp.path()).unwrap());
    assert_eq!(child(temp.path(), "partial").code(), Some(77));
    let lock = temp.path().join(".dreamlist/lock");
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o444)).unwrap();
    let status = Library::open_status(temp.path());
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(
        status,
        dreamlist::storage::library::OpenStatus::Unavailable {
            recovery_pending: true,
            ..
        }
    ));
    assert_eq!(Library::open(temp.path()).unwrap().catalog().tabs.len(), 2);
}
