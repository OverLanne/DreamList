use super::super::transaction::hash_file;
use super::*;
use crate::domain::model::{DraftCard, Media};
use image::{
    ImageEncoder,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use std::collections::HashMap;

fn photo() -> Vec<u8> {
    let image = image::RgbImage::from_pixel(1440, 180, image::Rgb([33, 66, 122]));
    let mut png = Vec::new();
    PngEncoder::new_with_quality(
        &mut png,
        CompressionType::Uncompressed,
        FilterType::NoFilter,
    )
    .write_image(&image, 1440, 180, image::ExtendedColorType::Rgb8)
    .unwrap();
    png
}

fn fixture(root: &Path) -> (Library, CardId) {
    let mut lib = Library::create_for_ui(root).unwrap();
    let mut draft = DraftCard::new("2026-12-01T12:00:00+03:00".parse().unwrap());
    draft.title = Some("Снимок".into());
    let mut files = HashMap::new();
    for name in ["первая", "вторая", "третья"] {
        let id = MediaId::new();
        draft.media.push(Media {
            id,
            path: format!("media/{id}.png"),
            original_name: name.into(),
            kind: MediaKind::Photo,
            width: 1440,
            height: 180,
            duration_ms: None,
        });
        files.insert(id, photo());
    }
    draft.cover = Some(draft.media[0].id);
    lib.save_new(&draft, &[], &files).unwrap();
    let id = draft.media[2].id;
    let policies = BTreeMap::from([(
        draft.id,
        Edits::from([
            (
                draft.media[1].id,
                Decision {
                    hash: hash(&files[&draft.media[1].id]),
                    mode: Mode::Compact,
                },
            ),
            (
                id,
                Decision {
                    hash: hash(&files[&id]),
                    mode: Mode::Original,
                },
            ),
        ]),
    )]);
    fs::write(
        root.join(media_quality::STORE),
        serde_json::to_vec(&policies).unwrap(),
    )
    .unwrap();
    let old = lib.cinema().unwrap();
    let mut next = old.clone();
    let mut t = Title::new("Аниме".into());
    t.name = "Серия".into();
    let tid = t.id;
    next.catalog.ids.push(tid);
    next.titles.insert(tid, t);
    lib.save_cinema(&old, next, Some((tid, photo()))).unwrap();
    (lib, draft.id)
}

#[test]
fn destination_rejects_nested_aliases_collisions_and_unsafe_names() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("source");
    let lib = Library::create_for_ui(&root).unwrap();
    let nested = root.join("notes");
    let alias = temp.path().join("nested");
    std::os::unix::fs::symlink(&nested, &alias).unwrap();
    for name in [
        "",
        "..",
        ".",
        "bad/name",
        "a:b",
        "source",
        "  source  ",
        "nested",
    ] {
        assert!(destination(lib.root(), temp.path(), name).is_err());
    }
    for folder in [&root, &nested, &alias] {
        assert!(destination(lib.root(), folder, "copy").is_err());
    }
    let cancel = AtomicBool::new(false);
    std::os::unix::fs::symlink(temp.path(), root.join("cycle")).unwrap();
    assert!(Inventory::scan(&root, &cancel).is_err());
}

#[test]
#[cfg(target_os = "macos")]
fn profiles_preserve_source_ids_originals_and_valid_cover_hashes() {
    let temp = tempfile::tempdir().unwrap();
    let (lib, card) = fixture(&temp.path().join("source"));
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(lib.root(), &cancel).unwrap();
    assert_eq!(inv.counts, [3, 1]);
    assert_eq!(inv.protected, [1, 0]);
    let keep = HashSet::from([inv.assets.iter().position(|a| a.label == "вторая").unwrap()]);
    let original = lib.read_card(card).unwrap().card().manifest.clone();
    for profiles in [[0, 0], [1, 2]] {
        let plan = Plan::prepare(&inv, profiles, &cancel).unwrap();
        let dest = destination(lib.root(), temp.path(), &format!("copy-{}", profiles[0])).unwrap();
        let estimate = plan.sizes(&inv, &keep);
        if profiles == [0, 0] {
            assert_eq!(estimate, inv.sizes)
        } else {
            assert!(estimate[0] < inv.sizes[0] && estimate[1] < inv.sizes[1]);
        }
        let size = publish(&inv, &plan, &keep, &dest, 0, &cancel).unwrap();
        let copy = Library::open(&dest).unwrap();
        assert_eq!(
            size,
            Inventory::scan(copy.root(), &cancel)
                .unwrap()
                .sizes
                .iter()
                .sum::<u64>()
        );
        let copied = copy.read_card(card).unwrap().card().manifest.clone();
        assert_eq!(copied.cover, original.cover);
        assert_eq!(
            Policies::load(copy.root())
                .unwrap()
                .get(card, copied.media[1].id, &hash(&photo())),
            Some(Mode::Original)
        );
        assert_eq!(copied.media[1..], original.media[1..]);
        let cinema = copy.cinema().unwrap();
        let title = &cinema.titles[&cinema.catalog.ids[0]];
        let path = cinema.cover_path(title.id).unwrap();
        assert_eq!(
            hash_file(path).unwrap(),
            *title.cover_digest.as_ref().unwrap()
        );
        if profiles == [0, 0] {
            assert_eq!(copied, original);
            assert_eq!(fs::read(path).unwrap(), photo());
        } else {
            assert_eq!(copied.media[0].width, 1024);
            assert_eq!(copied.media[0].id, original.media[0].id);
            assert_eq!(image::image_dimensions(path).unwrap().0, 720);
            assert!(
                !dest
                    .join("notes")
                    .join(card.to_string())
                    .join(&original.media[0].path)
                    .exists()
            );
        }
        assert_eq!(
            Inventory::scan(lib.root(), &cancel).unwrap().files,
            inv.files
        );
    }
}

#[test]
fn cancelled_changed_oversized_or_occupied_destinations_never_publish() {
    let temp = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(&temp.path().join("source")).unwrap();
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(lib.root(), &cancel).unwrap();
    let plan = Plan::prepare(&inv, [0, 0], &cancel).unwrap();
    let dest = destination(lib.root(), temp.path(), "copy").unwrap();
    let copy = |limit| publish(&inv, &plan, &HashSet::new(), &dest, limit, &cancel);
    cancel.store(true, Ordering::Relaxed);
    assert!(copy(0).is_err());
    assert!(!dest.exists());
    cancel.store(false, Ordering::Relaxed);
    assert!(copy(1).is_err());
    assert!(!dest.exists());
    fs::write(lib.root().join("added"), "unexpected").unwrap();
    assert!(copy(0).is_err());
    assert!(!dest.exists());
    fs::write(&dest, "occupied").unwrap();
    assert!(copy(0).is_err());
    assert_eq!(fs::read_to_string(&dest).unwrap(), "occupied");
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
}

#[test]
fn prepared_images_use_independent_verified_ranges() {
    let temp = tempfile::tempdir().unwrap();
    let (lib, _) = fixture(&temp.path().join("source"));
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(lib.root(), &cancel).unwrap();
    let plan = Plan::prepare(&inv, [1, 2], &cancel).unwrap();
    let mut ids = plan.changes.keys().copied();
    let first = ids.next().unwrap();
    let second = ids.next().unwrap();
    let intact = plan.prepared(second).unwrap();
    let data = plan.prepared(first).unwrap();
    plan.temp
        .write_all_at(&[data[0] ^ 1], plan.changes[&first].offset)
        .unwrap();
    assert!(plan.prepared(first).is_err());
    assert_eq!(plan.prepared(second).unwrap(), intact);
    let dest = destination(lib.root(), temp.path(), "copy").unwrap();
    assert!(publish(&inv, &plan, &HashSet::new(), &dest, 0, &cancel).is_err());
    assert!(!dest.exists());
}

#[test]
#[cfg(target_os = "macos")]
fn replace_preserves_verified_archives_and_live_lock() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("source");
    let (mut live, id) = fixture(&root);
    let original = live.read_card(id).unwrap().card().manifest.clone();
    let prior = live.create_backup().unwrap();
    let prior_hash = hash_file(&prior).unwrap();
    // Restored libraries may have no empty staging directory.
    fs::remove_dir(root.join(".dreamlist/staging")).unwrap();
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(&root, &cancel).unwrap().for_wizard();
    assert_eq!(
        wizard_destination(&inv.root, &root, "copy").unwrap(),
        inv.root
    );
    assert_eq!(
        wizard_destination(&inv.root, temp.path(), "source").unwrap(),
        inv.root
    );
    assert!(wizard_destination(&inv.root, &root.join("notes"), "copy").is_err());
    let plan = Plan::prepare(&inv, [1, 1], &cancel).unwrap();
    let (info, _, warning) = replace(&mut live, &inv, &plan, &inv.originals, &cancel, |lib| {
        lib.storage_info()
    })
    .unwrap();
    assert!(warning.is_none());
    assert_eq!(live.root(), inv.root);
    assert!(Library::open(&root).is_err());
    assert_eq!(hash_file(&prior).unwrap(), prior_hash);
    assert_eq!(info.archives.len(), 2);
    assert!(info.archives.iter().all(|a| a.zip && a.available));
    let file = root.join(format!(".dreamlist/archives/{}.zip", info.archives[0].id));
    let restore = temp.path().join("restored");
    fs::create_dir(&restore).unwrap();
    crate::storage::zip_snapshot::extract(&file, &restore).unwrap();
    let restored = Library::open(&restore).unwrap();
    assert_eq!(restored.read_card(id).unwrap().card().manifest, original);
    assert!(!restore.join(".dreamlist/archives").exists());
    assert_ne!(
        live.read_card(id).unwrap().card().manifest.media[0].path,
        original.media[0].path
    );
    assert_eq!(
        live.read_card(id).unwrap().card().manifest.media[2].path,
        original.media[2].path
    );
    assert_eq!(live.cinema().unwrap().active_titles().count(), 1);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
    drop(live);
    let reopened = Library::open_for_ui(&root).unwrap();
    assert_eq!(reopened.storage_info().unwrap().archives.len(), 2);
    assert!(reopened.read_card(id).is_ok());
}

#[test]
#[cfg(target_os = "macos")]
fn aborted_replacement_preserves_original_and_backup() {
    for cancel_late in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let (mut live, id) = fixture(&temp.path().join("live"));
        let original = live.read_card(id).unwrap().card().manifest.clone();
        let cancel = AtomicBool::new(false);
        let inv = Inventory::scan(live.root(), &cancel).unwrap().for_wizard();
        let plan = Plan::prepare(&inv, [1, 1], &cancel).unwrap();
        let result = replace(&mut live, &inv, &plan, &inv.originals, &cancel, |_| {
            if cancel_late {
                cancel.store(true, Ordering::Relaxed);
                Ok(())
            } else {
                Err("Ошибка загрузки данных".into())
            }
        });
        assert!(result.is_err());
        assert_eq!(live.read_card(id).unwrap().card().manifest, original);
        assert_eq!(live.storage_info().unwrap().archives.len(), 1);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }
}

#[test]
#[cfg(target_os = "macos")]
fn replacement_stops_on_archive_failure_or_concurrent_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Library::create_for_ui(&dir.path().join("live")).unwrap();
    let cancel = AtomicBool::new(false);
    let root = live.root().to_owned();
    let manifest = fs::read(root.join("library.json")).unwrap();
    let blocked = root.join(ARCHIVES);
    fs::write(&blocked, "occupied").unwrap();
    let inv = Inventory::scan(&root, &cancel).unwrap().for_wizard();
    let plan = Plan::prepare(&inv, [0, 0], &cancel).unwrap();
    assert!(replace(&mut live, &inv, &plan, &inv.originals, &cancel, |_| Ok(())).is_err());
    assert_eq!(fs::read_to_string(&blocked).unwrap(), "occupied");
    fs::remove_file(blocked).unwrap();
    let inv = Inventory::scan(&root, &cancel).unwrap().for_wizard();
    let plan = Plan::prepare(&inv, [0, 0], &cancel).unwrap();
    let external = root.join("concurrent.txt");
    let result = replace(&mut live, &inv, &plan, &inv.originals, &cancel, |_| {
        fs::write(&external, "new")?;
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(external).unwrap(), "new");
    assert_eq!(fs::read(root.join("library.json")).unwrap(), manifest);
    assert_eq!(live.storage_info().unwrap().archives.len(), 1);
}

#[test]
#[cfg(target_os = "macos")]
fn staged_backup_damage_blocks_exchange() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Library::create_for_ui(&dir.path().join("live")).unwrap();
    let cancel = AtomicBool::new(false);
    let inv = Inventory::scan(live.root(), &cancel).unwrap().for_wizard();
    let plan = Plan::prepare(&inv, [0, 0], &cancel).unwrap();
    let result = replace(
        &mut live,
        &inv,
        &plan,
        &inv.originals,
        &cancel,
        |candidate| {
            let name = &candidate.storage_info()?.archives[0].name;
            fs::write(candidate.root().join(ARCHIVES).join(name), b"broken")?;
            Ok(())
        },
    );
    assert!(result.is_err());
    let original = live.storage_info().unwrap();
    assert_eq!(original.archives.len(), 1);
    assert!(original.archives[0].bytes > 6);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn manual_backup_refuses_reused_library_path() {
    let dir = tempfile::tempdir().unwrap();
    let live = Library::create_for_ui(&dir.path().join("live")).unwrap();
    fs::rename(live.root(), dir.path().join("moved")).unwrap();
    let other = Library::create_for_ui(live.root()).unwrap();
    assert!(live.create_backup().is_err());
    assert!(other.storage_info().unwrap().archives.is_empty());
}
