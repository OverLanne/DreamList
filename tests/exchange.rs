use dreamlist::storage::{
    exchange::{self, Section},
    library::Library,
};
use std::{fs, io::Read, path::Path};
const NOTES: &str = "DreamList/1 Заметки\nРазделитель: ***\nID: 1\nНазвание: Ночной поезд\nДата: 2026-11-17T06:30:00+03:00\nКоллекции: [\"Дневник\"]\nТеги: [\"сон\"]\nСвязи: [2]\nОписание:\n  Пустая платформа.\n  ***\n  Подходит поезд.\n  \nКомментарий:\n  Повторить\n***\nID: 2\nДата: 2026-11-18T07:00:00+03:00\nКоллекции: [\"Наброски\"]\nОписание:\n  Свет в окне.\n";
const CINEMA: &str = "DreamList/1 Кинотека\nРазделитель: ---\nID: 1\nНазвание: Орбита тишины\nФормат: Сериал\nКатегория: Аниме\nХронология: 1\nПроизведение: 1\nПорядок: 1\nНазвание хронологии: Орбита\nОписание:\n  =SUM(1,2)\n---\nID: 2\nНазвание: Нулевой рейс\nФормат: Фильм\nХронология: 1\nПроизведение: 2\nПорядок: 2\n---\nID: 3\nНазвание: Дальний берег\nФормат: Сериал\nКатегория: Аниме\nАнонс тайтла: да\nХронология: 1\nПроизведение: 1\nПорядок: 3\n---\nID: 4\nНазвание: Город после дождя\nФормат: Фильм\n";
fn insert(lib: &mut Library, section: Section, path: &Path, input: &str) {
    fs::write(path, input).unwrap();
    let (rows, _) = exchange::read(section, path).unwrap();
    exchange::import(lib, section, &rows).unwrap();
}
#[test]
fn cinema_txt_and_xlsx_keep_local_order_grouping_and_literal_text() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    let mut lib = Library::create_for_ui(&root).unwrap();
    let txt = dir.path().join("sample.txt");
    insert(&mut lib, Section::Cinema, &txt, CINEMA);
    for format in ["TXT", "XLSX"] {
        let path = dir
            .path()
            .join(format!("roundtrip.{}", format.to_lowercase()));
        let rows = exchange::load(&lib, Section::Cinema).unwrap();
        exchange::export(
            &lib,
            Section::Cinema,
            &rows,
            &[0, 1, 2, 3],
            format,
            "***",
            &path,
        )
        .unwrap();
        let (records, _) = exchange::read(Section::Cinema, &path).unwrap();
        let target = tempfile::tempdir().unwrap();
        let mut fresh = Library::create_for_ui(target.path()).unwrap();
        let copied = exchange::import(&mut fresh, Section::Cinema, &records)
            .unwrap()
            .unwrap();
        let project = &copied.links().chronologies[0];
        assert_eq!(project.works.len(), 2);
        assert_eq!(project.works[0].titles.len(), 2);
        assert_eq!(
            project
                .order
                .iter()
                .map(|id| copied.titles[id].name.as_str())
                .collect::<Vec<_>>(),
            ["Орбита тишины", "Нулевой рейс", "Дальний берег"]
        );
        assert_eq!(copied.titles[&project.order[0]].description, "=SUM(1,2)");
        assert!(copied.titles[&project.order[2]].upcoming);
        assert!(
            copied
                .active_titles()
                .all(|t| !lib.cinema().unwrap().titles.contains_key(&t.id))
        );
    }
    fs::write(&txt, CINEMA.replace("Порядок: 3", "Порядок: 1")).unwrap();
    assert!(exchange::read(Section::Cinema, &txt).is_err());
}
#[test]
fn notes_reopen_roundtrip_separator_links_and_archive_media() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    let mut lib = Library::create_for_ui(&root).unwrap();
    let txt = dir.path().join("sample.txt");
    insert(&mut lib, Section::Notes, &txt, &NOTES.replace('\n', "\r\n"));
    let rows = exchange::load(&lib, Section::Notes).unwrap();
    assert_eq!(rows.len(), 2);
    let a = rows
        .iter()
        .position(|r| r.name() == "Ночной поезд")
        .unwrap();
    let b = 1 - a;
    assert!(rows[a].collision("***"));
    assert!(!rows[b].collision("***"));
    exchange::export(&lib, Section::Notes, &rows, &[a, b], "TXT", "💠", &txt).unwrap();
    let (parsed, sep) = exchange::read(Section::Notes, &txt).unwrap();
    assert_eq!(sep, "💠");
    assert_eq!(parsed[0].get("Связи"), "[2]");
    assert!(parsed[0].get("Описание").ends_with('\n'));
    assert_eq!(parsed[0].get("Комментарий"), "Повторить");
    let fresh = tempfile::tempdir().unwrap();
    let mut copy = Library::create_for_ui(fresh.path()).unwrap();
    exchange::import(&mut copy, Section::Notes, &parsed).unwrap();
    drop(copy);
    assert_eq!(
        Library::open_for_ui(fresh.path())
            .unwrap()
            .indexed_card_ids()
            .unwrap()
            .len(),
        2
    );
    let card = root.join("notes").join(&rows[a].source);
    let manifest = card.join("card.json");
    let media = uuid::Uuid::new_v4();
    let file = format!("media/{media}.png");
    let mut json: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    json["media"] = serde_json::json!([{"id":media,"path":file,"original_name":"Платформа.png","kind":"photo","width":1,"height":1,"duration_ms":null}]);
    fs::write(&manifest, serde_json::to_vec(&json).unwrap()).unwrap();
    fs::create_dir_all(card.join("media")).unwrap();
    let image = include_bytes!("../assets/cinema/backgrounds/orbit.png");
    fs::write(card.join(file), image).unwrap();
    let rows = exchange::load(&lib, Section::Notes).unwrap();
    let zip = dir.path().join("notes.zip");
    exchange::export(&lib, Section::Notes, &rows, &[a, b], "ZIP", "---", &zip).unwrap();
    let mut archive = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
    let mut bytes = vec![];
    archive
        .by_name("Ночной поезд_2026-11-17_1/media/01_Платформа.png")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, image);
    assert!(archive.by_name("2026-11-18_2/Описание.txt").is_ok());
    let archive = dir.path().join("backup.zip");
    exchange::backup(&lib, &archive).unwrap();
    let mut backup = zip::ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
    assert!(backup.by_name("library.json").is_ok());
    assert!(exchange::backup(&lib, &root.join("recursive.zip")).is_err());
    fs::write(&txt, NOTES.replace("  ***\n", "***\n")).unwrap();
    assert!(exchange::read(Section::Notes, &txt).is_err());
}

#[test]
fn paused_export_can_be_discarded_without_replacing_existing_destination() {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(&dir.path().join("library")).unwrap();
    let path = dir.path().join("backup.zip");
    fs::write(&path, "previous").unwrap();
    let progress = exchange::Progress::default();
    progress.pause(true);
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| exchange::backup_with(&lib, &path, &progress));
        progress.stop(false);
        assert!(worker.join().unwrap().is_err());
    });
    assert_eq!(fs::read(path).unwrap(), b"previous");
}

#[test]
fn partially_imported_notes_keep_only_the_confirmed_prefix_and_its_links() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    let mut lib = Library::create_for_ui(&root).unwrap();
    let sample = dir.path().join("input.txt");
    let mut data = String::from("DreamList/1 Заметки\nРазделитель: ---\n");
    for id in 1..=200 {
        if id > 1 {
            data.push_str("---\n");
        }
        data.push_str(&format!(
            "ID: {id}\nНазвание: Запись {id}\nДата: 2026-12-11T08:00:00+03:00\n"
        ));
        if id == 1 {
            data.push_str("Связи: [200]\n");
        }
        data.push_str("Описание:\n");
        data.push_str(&"  Абзац для проверки\n".repeat(300));
    }
    fs::write(&sample, data).unwrap();
    let (rows, _) = exchange::read(Section::Notes, &sample).unwrap();
    let progress = exchange::Progress::default();
    let keep = std::thread::scope(|scope| {
        let worker =
            scope.spawn(|| exchange::import_with(&mut lib, Section::Notes, &rows, &progress));
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while progress.snapshot().done == 0 {
            assert!(std::time::Instant::now() < limit && !worker.is_finished());
            std::thread::yield_now();
        }
        assert!(progress.pause(true));
        let keep = progress.snapshot().done;
        assert!((1..200).contains(&keep));
        progress.stop(true);
        worker.join().unwrap().unwrap();
        keep
    });
    drop(lib);
    let imported = exchange::load(&Library::open_for_ui(&root).unwrap(), Section::Notes).unwrap();
    assert_eq!(imported.len(), keep);
    assert_eq!(
        imported
            .iter()
            .find(|r| r.name() == "Запись 1")
            .unwrap()
            .get("Связи"),
        "[]"
    );
}
