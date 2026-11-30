use dreamlist::app::import_staging::ImportJob;
use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering},
};
#[test]
fn staging_accepts_more_than_twenty_attachments() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.bin");
    fs::write(&source, [42]).unwrap();
    let mut job = ImportJob::new(root.path(), 21).unwrap();
    let cancel = AtomicBool::new(false);
    for _ in 0..21 {
        job.copy_source(&source, &cancel, |_, _| {}).unwrap();
    }
    assert_eq!(job.prepared().len(), 21);
}
#[test]
fn copied_original_is_unchanged_and_job_cleanup_is_scoped() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.bin");
    let content = vec![42; 200_000];
    fs::write(&source, &content).unwrap();
    let mut job = ImportJob::new(root.path(), 1).unwrap();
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
    let mut job = ImportJob::new(root.path(), 1).unwrap();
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

#[test]
fn concurrent_source_change_rejects_mixed_copy_and_allows_a_clean_retry() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.bin");
    fs::write(&source, vec![1; 200_000]).unwrap();
    let modified = fs::metadata(&source).unwrap().modified().unwrap();
    let mut job = ImportJob::new(root.path(), 1).unwrap();
    let mut changed = false;
    let result = job.copy_source(&source, &AtomicBool::new(false), |done, _| {
        if done > 0 && !changed {
            changed = true;
            fs::write(&source, vec![2; 200_000]).unwrap();
            fs::File::options()
                .write(true)
                .open(&source)
                .unwrap()
                .set_modified(modified + std::time::Duration::from_secs(2))
                .unwrap();
        }
    });
    assert!(result.unwrap_err().contains("изменился"));
    assert!(job.prepared().is_empty());
    let prepared = job
        .copy_source(&source, &AtomicBool::new(false), |_, _| {})
        .unwrap();
    assert_eq!(fs::read(&prepared.path).unwrap(), vec![2; 200_000]);
}

#[test]
fn job_drop_does_not_follow_a_replaced_library_root() {
    let parent = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = parent.path().join("library");
    fs::create_dir(&root).unwrap();
    let original = parent.path().join("original.bin");
    fs::write(&original, b"original").unwrap();
    let mut job = ImportJob::new(&root, 1).unwrap();
    let staged = job
        .copy_source(&original, &AtomicBool::new(false), |_, _| {})
        .unwrap()
        .path
        .clone();
    let real_root = fs::canonicalize(&root).unwrap();
    let relative = staged
        .parent()
        .unwrap()
        .strip_prefix(&real_root)
        .unwrap()
        .to_owned();
    let foreign = outside.path().join(relative);
    fs::create_dir_all(&foreign).unwrap();
    fs::write(foreign.join("keep.txt"), b"preserve").unwrap();
    let moved = parent.path().join("moved-library");
    fs::rename(&root, &moved).unwrap();
    std::os::unix::fs::symlink(outside.path(), &root).unwrap();
    drop(job);
    assert_eq!(fs::read(foreign.join("keep.txt")).unwrap(), b"preserve");
    assert!(original.exists());
}
