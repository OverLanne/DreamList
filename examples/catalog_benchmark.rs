//! P12 data-path benchmark on disposable fixtures. An optional test executable can reuse the fixture.
use dreamlist::{
    app::{
        search_index::{Query, SearchIndex},
        session::Session,
    },
    domain::{
        ids::{CardId, CardNumber, MediaId, TagId},
        model::{CardManifest, Media, MediaKind, SavedCard, Tag, name_key},
        rich_text::Document,
    },
    storage::{
        library::Library,
        settings::{Settings, SettingsStore},
    },
};
use std::{fs, time::Instant};
fn main() {
    let count: usize = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(10_000);
    assert!((1..=100_000).contains(&count));
    let root = tempfile::tempdir().unwrap();
    let settings = tempfile::tempdir().unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let base = library.catalog().clone();
    let mut catalog = base.clone();
    for index in 0..500 {
        let name = format!("Тег {index:03}");

        catalog.tags.push(Tag {
            id: TagId::new(),
            key: name_key(&name),
            name,
            color: None,
        });
    }
    library.save_catalog(&base, catalog.clone()).unwrap();
    let mut previous = None;
    let description = Document::from_plain(&format!(
        "{}маркер поиска 🌙",
        "Синтетический сон о лесе и море. ".repeat(32)
    ));
    let plain = description.plain();
    let document = serde_json::to_vec(&description).unwrap();
    let mut poster = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        512,
        512,
        image::Rgba([30, 20, 45, 255]),
    ))
    .write_to(&mut poster, image::ImageFormat::Png)
    .unwrap();
    for i in 1..=count {
        let mut manifest: CardManifest =
            serde_json::from_str(include_str!("../tests/fixtures/no_title/card.json")).unwrap();
        manifest.id = CardId::new();
        manifest.number = CardNumber::new(i as u64).unwrap();
        manifest.title = (i % 3 != 0).then(|| format!("Тестовая карточка {i}"));
        manifest.tags = vec![catalog.tags[i % catalog.tags.len()].id];
        if i % 5 == 0 {
            manifest
                .tags
                .push(catalog.tags[(i + 1) % catalog.tags.len()].id);
        }
        manifest.tabs = if i % 7 == 0 {
            vec![]
        } else {
            vec![catalog.tabs[i % 2].id]
        };
        manifest.outgoing = previous.into_iter().collect();
        manifest.media.clear();
        manifest.cover = None;
        let folder = root.path().join(manifest.id.to_string());
        fs::create_dir(&folder).unwrap();
        if i <= count.min(1000) {
            let id = MediaId::new();
            manifest.media.push(Media {
                id,
                path: format!("media/{id}.png"),
                original_name: "fixture.png".into(),
                kind: MediaKind::Photo,
                width: 512,
                height: 512,
                duration_ms: None,
            });
            manifest.cover = Some(id);
            fs::create_dir(folder.join("previews")).unwrap();
            fs::create_dir(folder.join("media")).unwrap();
            fs::write(folder.join(format!("previews/{id}.png")), poster.get_ref()).unwrap();
            fs::write(folder.join(format!("media/{id}.png")), poster.get_ref()).unwrap();
        }
        fs::write(
            folder.join("card.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        fs::write(folder.join("description.json"), &document).unwrap();
        fs::write(folder.join("description.txt"), &plain).unwrap();
        fs::write(folder.join("note.txt"), "").unwrap();
        previous = Some(manifest.id);
    }
    drop(library);
    SettingsStore::open(settings.path())
        .unwrap()
        .save(&Settings {
            library_path: Some(root.path().to_owned()),
            reduce_motion: false,
        })
        .unwrap();
    let start = Instant::now();
    let session = Session::from_settings(settings.path()).unwrap().unwrap();
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(session.cards.len(), count);
    let mut timings = vec![];
    for text in ["маркер", "ЛЕСЕ", "не найдено", "№123", "тестовая"] {
        let query = Query::parse(text);
        for _ in 0..20 {
            let start = Instant::now();
            let matched = session
                .cards
                .iter()
                .filter(|card| session.search_index.matches(card.manifest.id, &query))
                .count();
            std::hint::black_box(matched);
            timings.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    timings.sort_by(f64::total_cmp);
    let p95 = timings[(timings.len() * 95 / 100).min(timings.len() - 1)];
    let start = Instant::now();
    let index = SearchIndex::new(&session.cards);
    let build_ms = start.elapsed().as_secs_f64() * 1000.;
    std::hint::black_box(index);
    let _typed_cards: &[SavedCard] = &session.cards;
    drop(session);
    let start = Instant::now();
    let first = Session::boot_state(settings.path())
        .unwrap()
        .session
        .unwrap()
        .unwrap();
    let first_ms = start.elapsed().as_secs_f64() * 1000.;
    assert!(first.partial);
    assert_eq!(first.cards.len(), count.min(64));
    let start = Instant::now();
    let complete = Session::finish_scan(first).unwrap();
    let scan_ms = start.elapsed().as_secs_f64() * 1000.;
    assert!(!complete.partial && complete.cards.len() == count);
    let rss = std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let rss = String::from_utf8(rss.stdout).unwrap().trim().to_string();
    println!("data_path_process_rss_kib={rss} (no window, renderer, or GPU)");
    println!("partial_first_page_ms={first_ms:.1} background_full_scan_ms={scan_ms:.1}");
    println!(
        "cards={count} description_utf8_bytes={} previews={} warm_cache_session_ms={load_ms:.1} search_p95_ms={p95:.2} index_rebuild_ms={build_ms:.1}",
        plain.len(),
        count.min(1000)
    );
    drop(complete);
    if let Some(executable) = std::env::args_os().nth(2) {
        assert!(
            std::process::Command::new(executable)
                .env("DREAMLIST_QA_SETTINGS", settings.path())
                .env("DREAMLIST_QA_PROFILE", "1")
                .status()
                .unwrap()
                .success()
        );
    }
}
