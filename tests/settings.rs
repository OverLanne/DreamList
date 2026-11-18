use dreamlist::storage::settings::{Settings, SettingsStore};
#[test]
fn settings_survive_restart_without_creating_or_modifying_library() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("Сны 🌙 отсутствуют");
    let directory = temp.path().join("Application Support");
    let mut store = SettingsStore::open(&directory).unwrap();
    assert_eq!(store.load().unwrap(), Settings::default());
    let settings = Settings {
        library_path: Some(missing.clone()),
        reduce_motion: true,
    };
    store.save(&settings).unwrap();
    drop(store);
    assert_eq!(
        SettingsStore::open(&directory).unwrap().load().unwrap(),
        settings
    );
    assert!(!missing.exists());
}
#[test]
fn unknown_version_and_corruption_are_not_reset() {
    for corrupt in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        drop(SettingsStore::open(temp.path()).unwrap());
        let path = temp.path().join("settings.sqlite");
        if corrupt {
            std::fs::write(&path, b"bad settings").unwrap();
        } else {
            rusqlite::Connection::open(&path)
                .unwrap()
                .execute_batch("PRAGMA user_version=77")
                .unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        assert!(SettingsStore::open(temp.path()).is_err());
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}

#[test]
fn motion_save_preserves_unavailable_library_and_boot_without_library() {
    use dreamlist::storage::settings::{Settings, SettingsStore, save_motion};
    let root = tempfile::tempdir().unwrap();
    save_motion(root.path(), true).unwrap();
    let boot = dreamlist::app::session::Session::boot_state(root.path()).unwrap();
    assert!(boot.reduce_motion && boot.session.unwrap().is_none());
    let missing = root.path().join("missing-library");
    SettingsStore::open(root.path())
        .unwrap()
        .save(&Settings {
            library_path: Some(missing.clone()),
            reduce_motion: true,
        })
        .unwrap();
    save_motion(root.path(), false).unwrap();
    let state = SettingsStore::open(root.path()).unwrap().load().unwrap();
    assert_eq!(state.library_path, Some(missing.clone()));
    assert!(!state.reduce_motion);
    let boot = dreamlist::app::session::Session::boot_state(root.path()).unwrap();
    assert!(!boot.reduce_motion && boot.session.is_err());
    assert!(!missing.exists());
}
