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
    card.begin_edit();
    let mut job = dreamlist::app::import_staging::ImportJob::new(&root, 0, 2).unwrap();
    let mut payloads = std::collections::HashMap::new();
    let mut posters = std::collections::HashMap::new();
    for file in ["photo.png", "video.mp4"] {
        let source = job
            .copy_source(
                &sources.join(file),
                &std::sync::atomic::AtomicBool::new(false),
                |_, _| {},
            )
            .unwrap()
            .clone();
        let decoded = dreamlist::app::media_decode::decode(&source).unwrap();
        let id = decoded.media.id;
        if let Some(poster) = decoded.poster {
            posters.insert(id, poster);
        }
        card.draft_mut().unwrap().media.push(decoded.media);
        payloads.insert(
            id,
            dreamlist::storage::card::MediaPayload::File {
                source: source.path,
                sha256: source.sha256,
                bytes: source.bytes,
            },
        );
    }
    card.save_payloads(&mut library, &payloads).unwrap();
    dreamlist::app::media_state::cache_posters(&root, card.saved().unwrap().manifest.id, &posters)
        .unwrap();
    let settings_path = std::env::var_os("DREAMLIST_QA_SETTINGS").map_or_else(
        || std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/media-test-settings"),
        std::path::PathBuf::from,
    );
    let mut settings = SettingsStore::open(&settings_path).unwrap();
    settings
        .save(&Settings {
            library_path: Some(root.clone()),
            reduce_motion: false,
        })
        .unwrap();
    println!("{}", root.display());
}
