use dreamlist::storage::transaction::{self, SourceFile};
use std::{collections::HashMap, fs};
const ID: &str = "10000000-0000-4000-8000-000000000099";
fn destination() -> String {
    format!("{ID}/media/20000000-0000-4000-8000-000000000001.mp4")
}
#[test]
fn source_is_streamed_and_original_remains_intact() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("original.mp4");
    let bytes = vec![7; 2 * 1024 * 1024];
    fs::write(&source, &bytes).unwrap();
    let hash = transaction::hash(&bytes);
    let path = destination();
    let expected = HashMap::from([(path.clone(), None)]);
    transaction::commit_with_sources(
        root.path(),
        vec![],
        vec![SourceFile {
            path: path.clone(),
            source: source.clone(),
            expected_hash: hash,
        }],
        &expected,
        |_| {},
    )
    .unwrap();
    assert_eq!(fs::read(root.path().join(path)).unwrap(), bytes);
    assert_eq!(fs::read(source).unwrap(), bytes);
}
#[test]
fn changed_prepared_source_never_reaches_destination() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("original.mp4");
    fs::write(&source, b"changed").unwrap();
    let path = destination();
    assert!(
        transaction::commit_with_sources(
            root.path(),
            vec![],
            vec![SourceFile {
                path: path.clone(),
                source,
                expected_hash: transaction::hash(b"original")
            }],
            &HashMap::from([(path.clone(), None)]),
            |_| {}
        )
        .is_err()
    );
    assert!(!root.path().join(path).exists());
    transaction::recover(root.path(), |_| {}).unwrap();
}
#[test]
fn interrupted_source_publication_rolls_back_without_touching_original() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("original.mp4");
    fs::write(&source, b"original").unwrap();
    let path = destination();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        transaction::commit_with_sources(
            root.path(),
            vec![],
            vec![SourceFile {
                path: path.clone(),
                source: source.clone(),
                expected_hash: transaction::hash(b"original"),
            }],
            &HashMap::from([(path.clone(), None)]),
            |stage| {
                if stage == "apply.0" {
                    panic!("simulated interruption");
                }
            },
        )
        .unwrap();
    }));
    assert!(result.is_err());
    transaction::recover(root.path(), |_| {}).unwrap();
    assert!(!root.path().join(path).exists());
    assert_eq!(fs::read(source).unwrap(), b"original");
}
