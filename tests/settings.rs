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
