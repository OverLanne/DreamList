// Serialize fork-based probes: child processes briefly inherit open lock descriptors before exec.
static PROCESS_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
use dreamlist::storage::library::Library;
use std::{
    fs,
    process::{Command, Stdio},
};
#[test]
fn reserved_numbers_survive_reopen_and_loss_of_one_counter() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    assert_eq!(library.reserve_number().unwrap().get(), 1);
    assert_eq!(library.reserve_number().unwrap().get(), 2);
    drop(library);
    let mut library = Library::open(temp.path()).unwrap();
    assert_eq!(library.reserve_number().unwrap().get(), 3);
    fs::remove_file(temp.path().join(".dreamlist/reservations.json")).unwrap();
    assert_eq!(library.reserve_number().unwrap().get(), 4);
    drop(library);
    // A stale manifest cannot lower the independently persisted upper bound.
    let path = temp.path().join("library.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["next_number"] = 1.into();
    fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let mut library = Library::open(temp.path()).unwrap();
    assert_eq!(library.reserve_number().unwrap().get(), 5);
}
#[test]
fn trash_numbers_raise_the_bound_and_cannot_be_reused_after_purge() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let id = "10000000-0000-4000-8000-000000000001";
    let folder = temp.path().join(".dreamlist/trash").join(id);
    fs::create_dir_all(&folder).unwrap();
    let mut card: serde_json::Value =
        serde_json::from_slice(&fs::read("tests/fixtures/no_title/card.json").unwrap()).unwrap();
    card["number"] = 100.into();
    fs::write(folder.join("card.json"), serde_json::to_vec(&card).unwrap()).unwrap();
    assert_eq!(library.reserve_number().unwrap().get(), 101);
    fs::remove_dir_all(&folder).unwrap();
    drop(library);
    assert_eq!(
        Library::open(temp.path())
            .unwrap()
            .reserve_number()
            .unwrap()
            .get(),
        102
    );
}
#[test]
fn numbering_worker() {
    let Some(root) = std::env::var_os("DREAMLIST_NUMBER_TEST_ROOT") else {
        return;
    };
    let point = std::env::var("DREAMLIST_NUMBER_TEST_POINT").unwrap();
    let mut library = Library::open(std::path::Path::new(&root)).unwrap();
    library
        .reserve_number_with_hook(|stage| {
            if stage == point {
                std::process::exit(77);
            }
        })
        .unwrap();
}
#[test]
fn reservation_crash_recovery_keeps_committed_numbers_consumed() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    for point in [
        "prepared",
        "apply.0",
        "apply.1",
        "committed",
        "cleanup.renamed",
        "retired",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let mut library = Library::create(temp.path()).unwrap();
        assert_eq!(library.reserve_number().unwrap().get(), 1);
        drop(library);
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "numbering_worker"])
            .env("DREAMLIST_NUMBER_TEST_ROOT", temp.path())
            .env("DREAMLIST_NUMBER_TEST_POINT", point)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(77));
        let mut library = Library::open(temp.path()).unwrap();
        let expected = if ["committed", "cleanup.renamed", "retired"].contains(&point) {
            3
        } else {
            2
        };
        assert_eq!(library.reserve_number().unwrap().get(), expected, "{point}");
    }
}
#[test]
fn malformed_reservation_history_is_not_discarded() {
    let _process_test = PROCESS_TEST.lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let path = temp.path().join(".dreamlist/reservations.json");
    fs::write(&path, b"broken").unwrap();
    assert!(library.reserve_number().is_err());
    assert_eq!(fs::read(path).unwrap(), b"broken");
}
