use dreamlist::app::{import_staging::ImportJob, media_decode::decode};
use std::{fs, io::Cursor, sync::atomic::AtomicBool};
#[test]
fn photo_is_validated_by_content_and_original_stays_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let image = image::RgbaImage::from_pixel(8, 4, image::Rgba([100, 50, 200, 128]));
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let source = root.path().join("wrong-extension.jpg");
    fs::write(&source, bytes.get_ref()).unwrap();
    let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
    let file = job
        .copy_source(&source, &AtomicBool::new(false), |_, _| {})
        .unwrap();
    let decoded = decode(file).unwrap();
    assert!(decoded.media.path.ends_with(".png"));
    assert_eq!((decoded.media.width, decoded.media.height), (8, 4));
    let poster = image::load_from_memory(&decoded.poster.unwrap())
        .unwrap()
        .to_rgba8();
    assert_eq!(poster.get_pixel(0, 0)[3], 128);
    assert_eq!(fs::read(&source).unwrap(), *bytes.get_ref());
}
#[test]
fn corrupt_images_and_renamed_executables_are_rejected() {
    for bytes in [
        b"\x89PNG\r\n\x1a\ncorrupt".as_slice(),
        b"MZthis is not a photo",
    ] {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("fake.png");
        fs::write(&source, bytes).unwrap();
        let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
        let file = job
            .copy_source(&source, &AtomicBool::new(false), |_, _| {})
            .unwrap();
        assert!(decode(file).is_err());
    }
}
#[test]
fn fake_mp4_header_does_not_make_a_playable_video() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("fake.mp4");
    fs::write(&source, b"\0\0\0\x18ftypisomnot a real movie").unwrap();
    let mut job = ImportJob::new(root.path(), 0, 1).unwrap();
    let file = job
        .copy_source(&source, &AtomicBool::new(false), |_, _| {})
        .unwrap();
    assert!(decode(file).is_err());
}
