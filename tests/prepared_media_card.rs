use dreamlist::{
    app::{card_session::CardSession, import_staging::ImportJob, media_decode::decode},
    storage::{card::MediaPayload, library::Library, trash::Action},
};
use std::{collections::HashMap, fs, sync::atomic::AtomicBool};
#[test]
fn prepared_original_survives_job_cleanup_and_reopens_with_card() {
    let root = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let path = source.path().join("photo.png");
    image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]))
        .save(&path)
        .unwrap();
    let mut library = Library::create(root.path()).unwrap();
    let mut job = ImportJob::new(root.path(), 21).unwrap();
    let prepared = job
        .copy_source(&path, &AtomicBool::new(false), |_, _| {})
        .unwrap()
        .clone();
    let decoded = decode(&prepared).unwrap();
    let media = decoded.media;
    let poster = decoded.poster.unwrap();
    let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
    editor.draft_mut().unwrap().media.push(media.clone());
    editor.draft_mut().unwrap().note = "Attachment regression fixture".into();
    editor.draft_mut().unwrap().cover = Some(media.id);
    let payload = MediaPayload::File {
        source: prepared.path,
        sha256: prepared.sha256,
        bytes: prepared.bytes,
        preview: Some(poster.clone()),
    };
    let mut payloads = HashMap::from([(media.id, payload)]);
    for _ in 0..20 {
        let prepared = job
            .copy_source(&path, &AtomicBool::new(false), |_, _| {})
            .unwrap();
        let decoded = decode(prepared).unwrap();
        payloads.insert(
            decoded.media.id,
            MediaPayload::File {
                source: prepared.path.clone(),
                sha256: prepared.sha256.clone(),
                bytes: prepared.bytes,
                preview: decoded.poster,
            },
        );
        editor.draft_mut().unwrap().media.push(decoded.media);
    }
    editor.save_payloads(&mut library, &payloads).unwrap();
    let card = editor.saved().unwrap().clone();
    drop(job);
    let stored = root
        .path()
        .join(card.manifest.id.to_string())
        .join(&media.path);
    let preview = root
        .path()
        .join(card.manifest.id.to_string())
        .join(format!("previews/{}.webp", media.id));
    assert_eq!(fs::read(&stored).unwrap(), fs::read(&path).unwrap());
    assert_eq!(fs::read(&preview).unwrap(), poster);
    library.move_card(card.manifest.id, Action::Trash).unwrap();
    assert!(!stored.exists() && !preview.exists());
    library
        .move_card(card.manifest.id, Action::Restore)
        .unwrap();
    assert_eq!(fs::read(&stored).unwrap(), fs::read(&path).unwrap());
    assert_eq!(fs::read(&preview).unwrap(), poster);
    drop(library);
    let mut library = Library::open(root.path()).unwrap();
    let mut reopened = CardSession::open(&library, card.manifest.id).unwrap();
    assert_eq!(reopened.saved().unwrap(), &card);
    assert_eq!(card.manifest.media.len(), 21);
    reopened.begin_edit();
    reopened.draft_mut().unwrap().media.clear();
    reopened.draft_mut().unwrap().cover = None;
    assert!(stored.exists(), "removal is deferred until save");
    reopened.cancel();
    assert_eq!(
        reopened.saved().unwrap().manifest.media,
        card.manifest.media
    );
    assert!(stored.exists());
    // Saving the same removal retires both the original and its derived preview.
    reopened.begin_edit();
    reopened.draft_mut().unwrap().media.clear();
    reopened.draft_mut().unwrap().cover = None;
    reopened
        .save_payloads(&mut library, &HashMap::new())
        .unwrap();
    assert!(!stored.exists());
    assert!(!preview.exists());
    assert!(path.exists(), "the user's source is never removed");
    assert!(
        library
            .read_card(card.manifest.id)
            .unwrap()
            .card()
            .manifest
            .media
            .is_empty()
    );
}
