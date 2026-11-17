use dreamlist::{domain::model::name_key, storage::library::Library};
#[test]
fn rename_reorder_and_conflict_preserve_catalog_ids() {
    let temp = tempfile::tempdir().unwrap();
    let mut library = Library::create(temp.path()).unwrap();
    let base = library.catalog().clone();
    let mut next = base.clone();
    next.tabs[0].name = "Лес".into();
    next.tabs[0].key = name_key("Лес");
    next.tabs.reverse();
    assert!(
        library
            .save_catalog(&base, next.clone())
            .unwrap()
            .index_error
            .is_none()
    );
    assert_eq!(library.catalog().tabs, next.tabs);
    assert!(library.save_catalog(&base, next).is_err());
    let base = library.catalog().clone();
    let mut next = base.clone();
    next.tabs.clear();
    assert!(library.save_catalog(&base, next).is_err());
    drop(library);
    assert_eq!(Library::open(temp.path()).unwrap().catalog(), &base);
}
