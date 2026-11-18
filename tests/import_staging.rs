use dreamlist::app::import_staging::ImportJob;
use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering},
};
#[test]
fn limit_rejects_whole_batch_before_creating_staging() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        ImportJob::new(root.path(), 19, 2)
            .unwrap_err()
            .contains("1")
    );
    assert!(!root.path().join(".dreamlist").exists());
}
#[test]
fn copied_original_is_unchanged_and_job_cleanup_is_scoped() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.bin");
    let content = vec![42; 200_000];
    fs::write(&source, &content).unwrap();
    let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
    let cancel = AtomicBool::new(false);
    let mut updates = vec![];
    let prepared = job
        .copy_source(&source, &cancel, |done, total| updates.push((done, total)))
        .unwrap()
        .clone();
    assert_eq!(fs::read(&prepared.path).unwrap(), content);
    assert_eq!(fs::read(&source).unwrap(), content);
    assert_eq!(prepared.bytes, 200_000);
    assert_eq!(updates.last(), Some(&(200_000, 200_000)));
    assert!(job.copy_source(&source, &cancel, |_, _| {}).is_err());
    drop(job);
    assert!(!prepared.path.exists());
    assert!(source.exists());
}
#[test]
fn cancellation_removes_only_partial_copy_and_releases_reserved_slot() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.bin");
    fs::write(&source, vec![1; 200_000]).unwrap();
    let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
    let cancel = AtomicBool::new(false);
    assert!(
        job.copy_source(&source, &cancel, |done, _| {
            if done > 0 {
                cancel.store(true, Ordering::Release);
            }
        })
        .is_err()
    );
    assert!(job.prepared().is_empty());
    cancel.store(false, Ordering::Release);
    assert!(job.copy_source(&source, &cancel, |_, _| {}).is_ok());
    assert_eq!(fs::metadata(&source).unwrap().len(), 200_000);
}
