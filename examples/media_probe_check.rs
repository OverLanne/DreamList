//! Decode a generated local MP4 fixture without a UI or user library.
fn main() {
    let path =
        std::path::PathBuf::from(std::env::args().nth(1).expect("generated MP4 fixture path"));
    let root = tempfile::tempdir().unwrap();
    let mut job = dreamlist::app::import_staging::ImportJob::new(root.path(), 0, 1).unwrap();
    let prepared = job
        .copy_source(&path, &std::sync::atomic::AtomicBool::new(false), |_, _| {})
        .unwrap();
    let decoded = dreamlist::app::media_decode::decode(prepared).unwrap();
    assert_eq!(
        decoded.media.kind,
        dreamlist::domain::model::MediaKind::Video
    );
    assert_eq!((decoded.media.width, decoded.media.height), (320, 240));
    assert!(decoded.media.duration_ms.unwrap() > 0);
    let poster =
        image::load_from_memory(&decoded.poster.expect("generated video must yield poster"))
            .unwrap();
    assert!(poster.width() <= 512 && poster.height() <= 512);
    println!("MP4 metadata, native first-frame decoding and PNG poster passed");
}
