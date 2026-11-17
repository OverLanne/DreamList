use dreamlist::{
    app::session::Session,
    storage::{
        library::Library,
        settings::{Settings, SettingsStore},
    },
};
#[test]
fn session_distinguishes_unconfigured_empty_unavailable_and_retains_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let settings_dir = tmp.path().join("settings");
    assert!(Session::from_settings(&settings_dir).unwrap().is_none());
    let library_path = tmp.path().join("library");
    drop(Library::create(&library_path).unwrap());
    let mut settings = SettingsStore::open(&settings_dir).unwrap();
    settings
        .save(&Settings {
            library_path: Some(library_path.clone()),
            reduce_motion: true,
        })
        .unwrap();
    let session = Session::from_settings(&settings_dir).unwrap().unwrap();
    assert!(session.cards.is_empty());
    assert!(session.reduce_motion);
    assert_eq!(session.tabs.len(), 2);
    assert!(Library::open(&library_path).is_err());
    drop(session);
    assert!(Library::open(&library_path).is_ok());
    settings
        .save(&Settings {
            library_path: Some(tmp.path().join("unavailable")),
            reduce_motion: false,
        })
        .unwrap();
    assert!(Session::from_settings(&settings_dir).is_err());
    assert!(!tmp.path().join("unavailable").exists());
}

#[test]
fn connecting_library_persists_only_a_successfully_opened_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let settings_dir = tmp.path().join("settings");
    let root = tmp.path().join("dreams");
    let session = Session::connect(&settings_dir, &root, true, false).unwrap();
    assert_eq!(
        SettingsStore::open(&settings_dir)
            .unwrap()
            .load()
            .unwrap()
            .library_path,
        Some(session.path.clone())
    );
    assert!(Session::connect(&settings_dir, &tmp.path().join("missing"), false, false).is_err());
    assert_eq!(
        SettingsStore::open(&settings_dir)
            .unwrap()
            .load()
            .unwrap()
            .library_path,
        Some(session.path.clone())
    );
    drop(session);
    let reopened = Session::from_settings(&settings_dir).unwrap().unwrap();
    assert_eq!(reopened.path, std::fs::canonicalize(root).unwrap());
}
