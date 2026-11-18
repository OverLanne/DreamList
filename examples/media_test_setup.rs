//! Creates only an isolated test library and test settings; never touches production settings.
use dreamlist::{
    app::card_session::CardSession,
    storage::{
        library::Library,
        settings::{Settings, SettingsStore},
    },
};
fn main() {
    let root = tempfile::Builder::new()
        .prefix("dreamlist-p07-ui-")
        .tempdir()
        .unwrap()
        .keep();
    let mut library = Library::create(&root).unwrap();
    let mut card = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    card.draft_mut().unwrap().title = Some("Проверка фото и видео".into());
    card.save(&mut library, &Default::default()).unwrap();
    let sources = root.join(".dreamlist/test-sources");
    std::fs::create_dir_all(&sources).unwrap();
    image::RgbaImage::from_fn(1400, 900, |x, y| {
        image::Rgba([(x / 6) as u8, (y / 4) as u8, 180, 255])
    })
    .save(sources.join("photo.png"))
    .unwrap();
    std::fs::copy(
        std::env::args()
            .nth(1)
            .expect("Path to generated MP4 fixture"),
        sources.join("video.mp4"),
    )
    .unwrap();
    let mut settings = SettingsStore::open(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/media-test-settings"),
    )
    .unwrap();
    settings
        .save(&Settings {
            library_path: Some(root.clone()),
            reduce_motion: false,
        })
        .unwrap();
    println!("{}", root.display());
}
