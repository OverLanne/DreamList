//! On-demand interchange. Nothing in this module is initialized by library opening or list rendering.
mod cinema;
mod notes;
mod progress;
pub use progress::{Progress, Snapshot};
mod text;
mod workbook;

use super::{
    library::Library,
    transaction::{Result, checked_path},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
};
pub use text::valid_separator;
use zip::{ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Cinema,
    Notes,
}
impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cinema => "Кинотека",
            Self::Notes => "Заметки",
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct Record {
    fields: BTreeMap<String, String>,
    pub source: String,
    pub groups: Vec<String>,
    media: Vec<(String, String)>,
}
impl Record {
    pub fn get(&self, k: &str) -> &str {
        self.fields.get(k).map_or("", String::as_str)
    }
    fn put(&mut self, k: &str, v: impl ToString) {
        self.fields.insert(k.into(), v.to_string());
    }
    pub fn note_links(&self) -> Result<Vec<u64>> {
        notes::links(self)
    }
    pub fn name(&self) -> &str {
        let n = self.get("Название");
        if n.is_empty() {
            "Без заголовка"
        } else {
            n
        }
    }
    pub fn media_count(&self) -> usize {
        self.media.len()
    }
    pub fn folder_for(&self, number: usize) -> String {
        let date = self.get("Дата").split('T').next().unwrap_or("");
        let name = safe_name(self.get("Название"));
        format!(
            "{}{date}_{}",
            if name.is_empty() {
                String::new()
            } else {
                format!("{name}_")
            },
            number
        )
    }
    pub fn media_names(&self) -> impl Iterator<Item = String> + '_ {
        self.media
            .iter()
            .enumerate()
            .map(|(i, (_, n))| format!("{:02}_{}", i + 1, safe_name(n)))
    }
    pub fn has_note_text(&self) -> bool {
        ["Название", "Описание", "Комментарий"]
            .iter()
            .any(|k| !self.get(k).trim().is_empty())
    }
    pub fn collision(&self, sep: &str) -> bool {
        !sep.is_empty()
            && ["Описание", "Комментарий"]
                .iter()
                .any(|k| self.get(k).lines().any(|line| line == sep))
    }
    pub fn duplicate_key(&self, section: Section) -> Vec<String> {
        let keys: &[&str] = if section == Section::Cinema {
            &["Название", "Формат", "Премьера"]
        } else {
            &["Название", "Дата", "Описание"]
        };
        keys.iter()
            .map(|k| crate::domain::model::name_key(self.get(k)))
            .collect()
    }
}
fn safe_name(s: &str) -> String {
    s.chars()
        .take(48)
        .map(|c| {
            if c.is_control() || "/\\:".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_matches([' ', '.'])
        .to_owned()
}

pub fn load(lib: &Library, section: Section) -> Result<Vec<Record>> {
    match section {
        Section::Cinema => cinema::records(&lib.cinema()?),
        Section::Notes => notes::records(lib),
    }
}
fn output(
    lib: &Library,
    path: &Path,
    progress: &Progress,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let parent = path
        .parent()
        .ok_or("Выберите папку назначения")?
        .canonicalize()?;
    if parent.starts_with(lib.root().canonicalize()?) {
        return Err("Сохраните экспорт за пределами папки библиотеки".into());
    }
    let stage = tempfile::tempdir_in(&parent)?;
    let file = stage.path().join("export");
    write(&file)?;
    fs::File::open(&file)?.sync_all()?;
    progress.finish()?;
    fs::rename(file, path)?;
    Ok(())
}
pub fn backup(lib: &Library, path: &Path) -> Result<()> {
    backup_with(lib, path, &Progress::default())
}
pub fn backup_with(lib: &Library, path: &Path, progress: &Progress) -> Result<()> {
    lib.ensure_readable()?;
    output(lib, path, progress, |tmp| {
        let job = super::zip_snapshot::Job::Export(progress);
        super::zip_snapshot::create(lib.root(), tmp, job)?;
        let bytes = progress.snapshot().bytes;
        progress.start("Проверка архива", 0)?;
        progress.set_total_bytes(bytes)?;
        super::zip_snapshot::verify(tmp, job).map(|_| ())
    })
}
pub fn export(
    lib: &Library,
    section: Section,
    rows: &[Record],
    selected: &[usize],
    format: &str,
    sep: &str,
    path: &Path,
) -> Result<()> {
    export_with(
        lib,
        section,
        rows,
        selected,
        format,
        sep,
        path,
        &Progress::default(),
    )
}
#[allow(clippy::too_many_arguments)]
pub fn export_with(
    lib: &Library,
    section: Section,
    rows: &[Record],
    selected: &[usize],
    format: &str,
    sep: &str,
    path: &Path,
    progress: &Progress,
) -> Result<()> {
    progress.start("Подготовка файла", selected.len())?;
    let mut set = selected
        .iter()
        .map(|&i| rows.get(i).cloned().ok_or("Выборка изменена"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let ids: HashMap<_, _> = set
        .iter()
        .enumerate()
        .map(|(i, r)| (r.get("ID").to_owned(), i + 1))
        .collect();
    for (i, r) in set.iter_mut().enumerate() {
        progress.check()?;
        r.put("ID", i + 1);
        if section == Section::Notes {
            let links = notes::links(r)?
                .iter()
                .filter_map(|n| ids.get(&n.to_string()).copied())
                .collect::<Vec<_>>();
            r.put("Связи", serde_json::to_string(&links)?);
            if format == "TXT" && !r.has_note_text() {
                return Err(
                    format!("Запись {} содержит только медиа. Выберите ZIP.", i + 1).into(),
                );
            }
        }
    }
    output(lib, path, progress, |tmp| match (section, format) {
        (_, "TXT") => {
            use std::io::Write;
            let mut writer = std::io::BufWriter::new(fs::File::create(tmp)?);
            write!(writer, "{}", text::header(section, sep)?)?;
            let mut content = String::new();
            for (i, r) in set.iter().enumerate() {
                if i > 0 {
                    writeln!(writer, "{sep}")?;
                }
                content.clear();
                text::append_record(section, r, &mut content);
                writer.write_all(content.as_bytes())?;
                progress.record(i + 1)?;
            }
            writer.flush()?;
            Ok(())
        }
        (Section::Cinema, "XLSX") => workbook::write(&set, tmp, progress),
        (Section::Notes, "ZIP") => {
            let mut bytes = 0;
            for r in &set {
                for (src, _) in &r.media {
                    progress.check()?;
                    bytes += fs::metadata(checked_path(lib.root(), src)?)?.len();
                }
            }
            progress.start("Запись заметок и вложений", set.len())?;
            progress.set_total_bytes(bytes)?;
            let mut zip = ZipWriter::new(fs::File::create(tmp)?);
            use std::io::Write;
            for (i, r) in set.iter().enumerate() {
                let folder = r.folder_for(i + 1);
                zip.start_file(
                    format!("{folder}/Описание.txt"),
                    SimpleFileOptions::default(),
                )?;
                zip.write_all(text::encode(section, std::slice::from_ref(r), "---")?.as_bytes())?;
                for ((src, _), name) in r.media.iter().zip(r.media_names()) {
                    let mut file = fs::File::open(checked_path(lib.root(), src)?)?;
                    zip.start_file(
                        format!("{folder}/media/{name}"),
                        SimpleFileOptions::default()
                            .large_file(file.metadata()?.len() >= u32::MAX as u64),
                    )?;
                    progress.copy(&mut file, &mut zip, true)?;
                }
                progress.record(i + 1)?;
            }
            zip.finish()?;
            Ok(())
        }
        _ => Err("Неподдерживаемый формат".into()),
    })
}
pub fn read(section: Section, path: &Path) -> Result<(Vec<Record>, String)> {
    let (rows, sep) = match path
        .extension()
        .and_then(|p| p.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "txt" => text::decode(section, &fs::read_to_string(path)?)?,
        "xlsx" if section == Section::Cinema => (workbook::read(path)?, String::new()),
        _ => return Err("Выберите TXT или, для кинотеки, XLSX".into()),
    };
    let mut ids = std::collections::HashSet::new();
    for (i, r) in rows.iter().enumerate() {
        let id = r.get("ID").parse::<u64>().unwrap_or(0);
        if id == 0 || !ids.insert(id) || id.to_string() != r.get("ID") {
            return Err(format!("Запись {}: некорректный или повторный ID", i + 1).into());
        }
    }
    match section {
        Section::Cinema => {
            cinema::merge(&super::cinema::Cinema::default(), &rows)?;
        }
        Section::Notes => notes::validate(&rows)?,
    }
    Ok((rows, sep))
}
pub fn import(
    lib: &mut Library,
    section: Section,
    rows: &[Record],
) -> Result<Option<super::cinema::Cinema>> {
    import_with(lib, section, rows, &Progress::default())
}
pub fn import_with(
    lib: &mut Library,
    section: Section,
    rows: &[Record],
    progress: &Progress,
) -> Result<Option<super::cinema::Cinema>> {
    progress.start("Подготовка записей", rows.len())?;
    match section {
        Section::Cinema => {
            let old = lib.cinema()?;
            let next = cinema::merge_with(&old, rows, Some(progress))?;
            Ok(Some(lib.save_cinema(&old, next, None)?))
        }
        Section::Notes => {
            notes::insert(lib, rows, progress)?;
            Ok(None)
        }
    }
}
const NOTE_FIELDS: &[&str] = &[
    "ID",
    "Название",
    "Дата",
    "Коллекции",
    "Теги",
    "Связи",
    "Описание",
    "Комментарий",
];
const TITLE_FIELDS: &[&str] = &[
    "ID",
    "Название",
    "Формат",
    "Стиль",
    "Категория",
    "Статус",
    "Просмотрено серий",
    "Всего серий",
    "Премьера",
    "Последняя серия",
    "Состояние выпуска",
    "Основная оценка",
    "Сюжет",
    "Анимация",
    "Главный герой",
    "Повествование",
    "Анонс тайтла",
    "Избранное",
    "Скачано",
    "Хронология",
    "Название хронологии",
    "Произведение",
    "Короткое название",
    "Порядок",
    "Название в связях",
    "Описание",
];
fn fields(s: Section) -> &'static [&'static str] {
    if s == Section::Cinema {
        TITLE_FIELDS
    } else {
        NOTE_FIELDS
    }
}
