//! Decode a generated local MP4 fixture without a UI or user library.
fn main() {
    let path =
        std::path::PathBuf::from(std::env::args().nth(1).expect("generated MP4 fixture path"));
    let prepared = dreamlist::app::import_staging::PreparedFile {
        bytes: std::fs::metadata(&path).unwrap().len(),
        original_name: "fixture.mp4".into(),
        path,
        sha256: String::new(),
    };
    let decoded = dreamlist::app::media_decode::decode(&prepared).unwrap();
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
