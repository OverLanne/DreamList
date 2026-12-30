//! Durable multi-file replace. Caller must hold the library OS lock throughout.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    old_hash: Option<String>,
    new_hash: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    id: Uuid,
    entries: Vec<Entry>,
    #[serde(default)]
    new_card: Option<String>,
}
#[derive(Debug)]
pub struct WriteFile {
    pub path: String,
    pub bytes: Vec<u8>,
}
/// A prepared attachment is copied, never loaded into a batch-sized Vec.
#[derive(Debug)]
pub struct SourceFile {
    pub path: String,
    pub source: PathBuf,
    pub expected_hash: String,
}
enum Content {
    Bytes(Vec<u8>),
    Source(PathBuf, String),
}
struct InputFile {
    path: String,
    content: Content,
}
fn inputs(files: Vec<WriteFile>, sources: Vec<SourceFile>) -> Vec<InputFile> {
    files
        .into_iter()
        .map(|f| InputFile {
            path: f.path,
            content: Content::Bytes(f.bytes),
        })
        .chain(sources.into_iter().map(|f| InputFile {
            path: f.path,
            content: Content::Source(f.source, f.expected_hash),
        }))
        .collect()
}
pub(crate) fn hash_file(path: &Path) -> Result<String> {
    hash_file_checked(path, || Ok(()))
}
pub(crate) fn hash_file_checked(path: &Path, check: impl Fn() -> Result<()>) -> Result<String> {
    let mut input = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check()?;
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}
fn optional_hash(path: &Path) -> Result<Option<String>> {
    match hash_file(path) {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}
fn copy_new(source: &Path, target: &Path) -> Result<String> {
    let mut input = File::open(source)?;
    if !input.metadata()?.is_file() {
        return Err(invalid("Источник транзакции не является файлом"));
    }
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        digest.update(&buffer[..count]);
    }
    output.sync_all()?;
    Ok(format!("{:x}", digest.finalize()))
}
pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn invalid(message: &str) -> Box<dyn std::error::Error + Send + Sync> {
    io::Error::new(io::ErrorKind::InvalidData, message).into()
}
/// Reject symlinks in every existing component, not merely at the leaf.
pub fn checked_path(root: &Path, relative: &str) -> Result<PathBuf> {
    if relative
        .split('/')
        .next()
        .is_some_and(|part| Uuid::parse_str(part).is_ok())
        && super::layout::active(root)?
    {
        return physical_path(root, &format!("notes/{relative}"));
    }
    if (relative == ".dreamlist/trash" || relative.starts_with(".dreamlist/trash/"))
        && !relative.starts_with(".dreamlist/trash/titles/")
        && relative != ".dreamlist/trash/titles"
        && super::layout::active(root)?
    {
        return physical_path(
            root,
            &relative.replacen(".dreamlist/trash", ".dreamlist/trash/notes", 1),
        );
    }
    physical_path(root, relative)
}
pub(super) fn physical_path(root: &Path, relative: &str) -> Result<PathBuf> {
    let meta = fs::symlink_metadata(root)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(invalid("Корень библиотеки недоступен или заменён ссылкой"));
    }
    if relative.is_empty() || relative.contains('\\') {
        return Err(invalid("Некорректный относительный путь"));
    }
    let mut result = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => result.push(part),
            _ => return Err(invalid("Путь выходит за библиотеку")),
        }
        match fs::symlink_metadata(&result) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(invalid("Символическая ссылка внутри библиотеки"));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(result)
}
fn sync_dir(path: &Path) -> Result<()> {
    File::open(path)?.sync_all()?;
    Ok(())
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
fn ensure_parent(root: &Path, path: &Path) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("Нет родительской папки"))?;
    let mut cursor = root.to_path_buf();
    for part in parent.strip_prefix(root)?.components() {
        cursor.push(part);
        if !cursor.exists() {
            fs::create_dir(&cursor)?;
            sync_dir(cursor.parent().unwrap())?;
        }
    }
    Ok(())
}
fn replace(
    root: &Path,
    relative: &str,
    source: &Path,
    expected_hash: &str,
    temporary: &Path,
    stage: &str,
    hook: &mut impl FnMut(&str),
) -> Result<()> {
    let target = checked_path(root, relative)?;
    ensure_parent(root, &target)?;
    // Temporary copies stay inside the journal directory, so retirement also
    // removes artifacts from a crash before rename. Originals/backups stay intact.
    match fs::remove_file(temporary) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    if copy_new(source, temporary)? != expected_hash {
        return Err(invalid("Данные журнала изменились перед публикацией"));
    }
    sync_dir(temporary.parent().unwrap())?;
    hook(&format!("{stage}.ready"));
    fs::rename(temporary, &target)?;
    hook(&format!("{stage}.renamed"));
    sync_dir(target.parent().unwrap())?;
    sync_dir(temporary.parent().unwrap())
}

fn validate_destination(path: &str) -> Result<()> {
    if let Some(relative) = path
        .strip_prefix("titles/")
        .or_else(|| path.strip_prefix(".dreamlist/trash/titles/"))
        && let Some((id, file)) = relative.split_once('/')
        && Uuid::parse_str(id).is_ok_and(|value| value.to_string() == id)
        && (matches!(file, "title.json" | "cover.png")
            || file
                .strip_prefix("cover-")
                .and_then(|name| {
                    name.strip_suffix(".png")
                        .or_else(|| name.strip_suffix(".webp"))
                })
                .is_some_and(|hash| {
                    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
                }))
    {
        return Ok(());
    }
    if [
        "library.json",
        ".dreamlist/catalog.json",
        ".dreamlist/titles-catalog.json",
        ".dreamlist/titles-catalog-v1.json",
        super::cinema::PRIORITIES,
        super::cinema::SEASONS,
        super::cinema::UNIVERSES,
        super::cinema::JOURNAL,
        super::cinema::review::PATH,
        ".dreamlist/compatibility.json",
        ".dreamlist/title-move.json",
        ".dreamlist/media-optimization-v1.json",
        ".dreamlist/media-optimization-v2.json",
        super::media_quality::STORE,
        ".dreamlist/layout-migration.json",
        ".dreamlist/layout-v2",
        ".dreamlist/move.json",
        ".dreamlist/reservations.json",
    ]
    .contains(&path)
    {
        return Ok(());
    }
    if let Some(relative) = path.strip_prefix(".dreamlist/trash/") {
        let parts: Vec<_> = relative.split('/').collect();
        if parts.len() == 2 && Uuid::parse_str(parts[0]).is_ok() && parts[1] == "card.json" {
            return Ok(());
        }
        return Err(invalid(
            "В корзине допускается только служебное изменение manifest",
        ));
    }
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() < 2 || Uuid::parse_str(parts[0]).is_err() {
        return Err(invalid("Неизвестное назначение журнала"));
    }
    let valid = if parts.len() == 2 {
        [
            "card.json",
            "description.json",
            "description.txt",
            "note.txt",
            "media_cleanup.json",
            "notes.json",
        ]
        .contains(&parts[1])
    } else {
        parts.len() == 3
            && ["media", "previews"].contains(&parts[1])
            && parts[2].split_once('.').is_some_and(|(id, ext)| {
                Uuid::parse_str(id).is_ok() && ["jpg", "jpeg", "png", "webp", "mp4"].contains(&ext)
            })
    };
    if valid {
        Ok(())
    } else {
        Err(invalid("Недопустимый файл карточки в журнале"))
    }
}
/// Hook is for fault injection; production passes a no-op. An error before
/// COMMITTED leaves recovery work. No reads or further writes may precede recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitOutcome {
    pub cleanup_pending: bool,
}
pub fn commit(root: &Path, files: Vec<WriteFile>, hook: impl FnMut(&str)) -> Result<CommitOutcome> {
    commit_checked(root, files, &std::collections::HashMap::new(), hook)
}
/// Compare loaded fingerprints again at backup time, closing the gap between
/// editor validation and transaction preparation.
pub fn commit_checked(
    root: &Path,
    files: Vec<WriteFile>,
    expected: &std::collections::HashMap<String, Option<String>>,
    hook: impl FnMut(&str),
) -> Result<CommitOutcome> {
    commit_with_sources(root, files, vec![], expected, hook)
}
pub fn commit_with_sources(
    root: &Path,
    files: Vec<WriteFile>,
    sources: Vec<SourceFile>,
    expected: &std::collections::HashMap<String, Option<String>>,
    hook: impl FnMut(&str),
) -> Result<CommitOutcome> {
    commit_inner(root, inputs(files, sources), expected, None, hook)
}
pub fn commit_new_card(
    root: &Path,
    card: &str,
    files: Vec<WriteFile>,
    expected: &std::collections::HashMap<String, Option<String>>,
    hook: impl FnMut(&str),
) -> Result<CommitOutcome> {
    commit_new_card_with_sources(root, card, files, vec![], expected, hook)
}
pub fn commit_new_card_with_sources(
    root: &Path,
    card: &str,
    files: Vec<WriteFile>,
    sources: Vec<SourceFile>,
    expected: &std::collections::HashMap<String, Option<String>>,
    hook: impl FnMut(&str),
) -> Result<CommitOutcome> {
    let files = inputs(files, sources);
    let id = Uuid::parse_str(card)?;
    if id.is_nil() || id.to_string() != card || checked_path(root, card)?.exists() {
        return Err(invalid("Папка карточки уже существует или ID некорректен"));
    }
    for name in [
        "card.json",
        "description.json",
        "description.txt",
        "note.txt",
    ] {
        if !files
            .iter()
            .any(|file| file.path == format!("{card}/{name}"))
        {
            return Err(invalid("Новая карточка не содержит полный набор файлов"));
        }
    }
    commit_inner(root, files, expected, Some(card.to_owned()), hook)
}
fn commit_inner(
    root: &Path,
    files: Vec<InputFile>,
    expected: &std::collections::HashMap<String, Option<String>>,
    new_card: Option<String>,
    mut hook: impl FnMut(&str),
) -> Result<CommitOutcome> {
    if files.is_empty() {
        return Err(invalid("Пустая транзакция"));
    }
    let staging = checked_path(root, ".dreamlist/staging")?;
    if !staging.exists() {
        ensure_parent(root, &staging.join("placeholder"))?;
    }
    // Do not start another operation while any earlier transaction is pending.
    if fs::read_dir(&staging)?.next().is_some() {
        return Err(invalid("Сначала требуется восстановление"));
    }
    let id = Uuid::new_v4();
    let folder = staging.join(id.to_string());
    fs::create_dir(&folder)?;
    sync_dir(&staging)?;
    let mut journal = Journal {
        version: 1,
        id,
        entries: vec![],
        new_card,
    };
    let mut destinations = HashSet::new();
    for (index, file) in files.into_iter().enumerate() {
        validate_destination(&file.path)?;
        if !destinations.insert(file.path.clone()) {
            return Err(invalid("Повторяющийся файл транзакции"));
        }
        let target = checked_path(root, &file.path)?;
        let old = optional_hash(&target)?;
        if let Some(fingerprint) = expected.get(&file.path)
            && old != *fingerprint
        {
            return Err(invalid("Файл изменился после загрузки карточки"));
        }
        if let Some(expected) = &old
            && copy_new(&target, &folder.join(format!("old-{index}")))? != *expected
        {
            return Err(invalid("Файл изменён во время резервирования"));
        }
        let new_path = folder.join(format!("new-{index}"));
        let new_hash = match file.content {
            Content::Bytes(bytes) => {
                write_new(&new_path, &bytes)?;
                hash(&bytes)
            }
            Content::Source(source, expected) => {
                let actual = copy_new(&source, &new_path)?;
                if actual != expected {
                    return Err(invalid("Подготовленное вложение изменилось"));
                }
                actual
            }
        };
        journal.entries.push(Entry {
            path: file.path,
            old_hash: old,
            new_hash,
        });
        hook(&format!("prepare.{index}"));
    }
    if let Some(card) = &journal.new_card {
        let bundle = folder.join("card");
        fs::create_dir(&bundle)?;
        for (index, entry) in journal.entries.iter().enumerate() {
            if let Some(relative) = entry.path.strip_prefix(&format!("{card}/")) {
                if entry.old_hash.is_some() {
                    return Err(invalid("У новой карточки найдены прежние файлы"));
                }
                let target = bundle.join(relative);
                ensure_parent(&bundle, &target)?;
                if copy_new(&folder.join(format!("new-{index}")), &target)? != entry.new_hash {
                    return Err(invalid("Вложение изменилось при подготовке папки"));
                }
                sync_dir(target.parent().unwrap())?;
                hook(&format!("bundle.{index}"));
            }
        }
        sync_dir(&bundle)?;
        hook("bundle.ready");
    }
    write_new(&folder.join("journal.json"), &serde_json::to_vec(&journal)?)?;
    sync_dir(&folder)?;
    write_new(&folder.join("PREPARED"), b"1")?;
    sync_dir(&folder)?;
    hook("prepared");
    if let Some(card) = &journal.new_card {
        let target = checked_path(root, card)?;
        if target.exists() {
            return Err(invalid("Папка карточки создана извне"));
        }
        fs::rename(folder.join("card"), &target)?;
        sync_dir(target.parent().ok_or("Нет родительской папки")?)?;
        sync_dir(&folder)?;
        hook("card.published");
    }
    for (index, entry) in journal.entries.iter().enumerate() {
        if journal
            .new_card
            .as_ref()
            .is_some_and(|card| entry.path.starts_with(&format!("{card}/")))
        {
            continue;
        }
        // Detect external writes since the backup was taken, before replacing.
        let target = checked_path(root, &entry.path)?;
        let current = optional_hash(&target)?;
        if current != entry.old_hash {
            return Err(invalid("Внешнее изменение во время сохранения"));
        }
        let source = folder.join(format!("new-{index}"));
        replace(
            root,
            &entry.path,
            &source,
            &entry.new_hash,
            &folder.join(format!("apply-{index}")),
            &format!("apply.{index}"),
            &mut hook,
        )?;
        hook(&format!("apply.{index}"));
    }
    for entry in &journal.entries {
        let current = optional_hash(&checked_path(root, &entry.path)?)?;
        if current.as_deref() != Some(&entry.new_hash) {
            return Err(invalid("Файл изменён перед фиксацией транзакции"));
        }
    }
    write_new(&folder.join("COMMITTED"), b"1")?;
    sync_dir(&folder)?;
    hook("committed");
    // Rename the whole journal to a cleanup-only name before deleting any backup.
    // A crash during recursive deletion must never masquerade as pending rollback.
    let cleanup_pending = retire(&staging, &folder, id, &mut hook).is_err();
    if !cleanup_pending {
        hook("retired");
    }
    Ok(CommitOutcome { cleanup_pending })
}
fn validate_staging_cleanup(folder: &Path) -> Result<()> {
    for item in fs::read_dir(folder)? {
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| invalid("Неизвестное имя в staging; файлы сохранены"))?;
        if name == "card" && item.file_type()?.is_dir() {
            fn check_bundle(path: &Path, relative: &str) -> Result<()> {
                for item in fs::read_dir(path)? {
                    let item = item?;
                    let name = item
                        .file_name()
                        .into_string()
                        .map_err(|_| invalid("Неизвестный файл bundle"))?;
                    let next = if relative.is_empty() {
                        name.clone()
                    } else {
                        format!("{relative}/{name}")
                    };
                    if item.file_type()?.is_dir()
                        && relative.is_empty()
                        && ["media", "previews"].contains(&name.as_str())
                    {
                        check_bundle(&item.path(), &next)?;
                    } else if item.file_type()?.is_file() {
                        validate_destination(&format!("{}/{next}", Uuid::nil()))?;
                    } else {
                        return Err(invalid(
                            "Неизвестный файл или ссылка в bundle; папка сохранена",
                        ));
                    }
                }
                Ok(())
            }
            check_bundle(&item.path(), "")?;
        } else {
            let internal = ["journal.json", "PREPARED", "COMMITTED"].contains(&name.as_str())
                || ["old-", "new-", "apply-", "rollback-"]
                    .iter()
                    .any(|prefix| {
                        name.strip_prefix(prefix).is_some_and(|number| {
                            !number.is_empty() && number.bytes().all(|v| v.is_ascii_digit())
                        })
                    });
            if !internal || !item.file_type()?.is_file() {
                return Err(invalid("Неизвестный файл в staging; папка сохранена"));
            }
        }
    }
    Ok(())
}
fn retire(staging: &Path, folder: &Path, id: Uuid, hook: &mut impl FnMut(&str)) -> Result<()> {
    validate_staging_cleanup(folder)?;
    let garbage = staging.join(format!("done-{id}"));
    fs::rename(folder, &garbage)?;
    sync_dir(staging)?;
    hook("cleanup.renamed");
    fs::remove_dir_all(garbage)?;
    sync_dir(staging)
}
pub fn recover(root: &Path, mut hook: impl FnMut(&str)) -> Result<usize> {
    let staging = checked_path(root, ".dreamlist/staging")?;
    if !staging.exists() {
        return Ok(0);
    }
    let mut recovered = 0;
    for item in fs::read_dir(&staging)? {
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| invalid("Некорректное имя журнала"))?;
        let folder = checked_path(root, &format!(".dreamlist/staging/{name}"))?;
        if !item.file_type()?.is_dir() {
            return Err(invalid("Неизвестный файл в staging"));
        }
        if let Some(id) = name.strip_prefix("done-") {
            Uuid::parse_str(id)?;
            validate_staging_cleanup(&folder)?;
            fs::remove_dir_all(folder)?;
            sync_dir(&staging)?;
            continue;
        }
        let id = Uuid::parse_str(&name)?;
        // No user file is modified before PREPARED is durable.
        if !folder.join("PREPARED").exists() {
            retire(&staging, &folder, id, &mut hook)?;
            recovered += 1;
            continue;
        }
        for name in ["journal.json", "PREPARED", "COMMITTED"] {
            let path = folder.join(name);
            if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(invalid("Ссылка в журнале"));
            }
        }
        let journal: Journal = serde_json::from_slice(&fs::read(folder.join("journal.json"))?)?;
        if journal.version != 1 || journal.id != id || journal.entries.is_empty() {
            return Err(invalid("Повреждённый журнал"));
        }
        if let Some(card) = &journal.new_card {
            let parsed = Uuid::parse_str(card)?;
            if parsed.is_nil() || parsed.to_string() != *card {
                return Err(invalid("Некорректная папка новой карточки"));
            }
            checked_path(root, card)?;
            if journal
                .entries
                .iter()
                .any(|e| e.path.starts_with(&format!("{card}/")) && e.old_hash.is_some())
            {
                return Err(invalid("Некорректный откат новой карточки"));
            }
        }
        let committed = folder.join("COMMITTED").exists();
        let mut destinations = HashSet::new();
        let mut rollback = vec![];
        // Validate the entire rollback set before changing a single target.
        for (index, entry) in journal.entries.iter().enumerate() {
            validate_destination(&entry.path)?;
            if !destinations.insert(&entry.path) {
                return Err(invalid("Дубли в журнале"));
            }
            let target = checked_path(root, &entry.path)?;
            let current_hash = optional_hash(&target)?;
            if committed {
                if current_hash.as_deref() != Some(&entry.new_hash) {
                    return Err(invalid("Зафиксированный файл изменён или утрачен"));
                }
            } else {
                if current_hash != entry.old_hash
                    && current_hash.as_deref() != Some(&entry.new_hash)
                {
                    return Err(invalid("Внешнее изменение мешает восстановлению"));
                }
                let old = if let Some(expected) = &entry.old_hash {
                    let path =
                        checked_path(root, &format!(".dreamlist/staging/{name}/old-{index}"))?;
                    if hash_file(&path)? != *expected {
                        return Err(invalid("Повреждена резервная копия"));
                    }
                    Some((path, expected.clone()))
                } else {
                    None
                };
                rollback.push((&entry.path, old));
            }
        }
        if !committed {
            for (index, (relative, old)) in rollback.into_iter().enumerate() {
                if let Some((source, expected_hash)) = old {
                    replace(
                        root,
                        relative,
                        &source,
                        &expected_hash,
                        &folder.join(format!("rollback-{index}")),
                        &format!("recover.{index}"),
                        &mut hook,
                    )?;
                } else {
                    let path = checked_path(root, relative)?;
                    if path.exists() {
                        fs::remove_file(&path)?;
                        sync_dir(path.parent().unwrap())?;
                    }
                }
                hook(&format!("recover.{index}"));
            }
        }
        // Batch note imports create all four files in fresh UUID directories.
        // After rollback remove only directories left empty by those creations.
        if !committed && journal.new_card.is_none() {
            for entry in &journal.entries {
                if entry.old_hash.is_none()
                    && let Some(id) = entry.path.strip_suffix("/card.json")
                    && Uuid::parse_str(id).is_ok()
                {
                    let dir = checked_path(root, id)?;
                    if dir.is_dir() && fs::read_dir(&dir)?.next().is_none() {
                        fs::remove_dir(&dir)?;
                        sync_dir(dir.parent().ok_or("Нет родительской папки")?)?;
                    }
                }
            }
        }
        if !committed && let Some(card) = &journal.new_card {
            let target = checked_path(root, card)?;
            if target.exists() {
                for name in ["media", "previews"] {
                    let sub = checked_path(root, &format!("{card}/{name}"))?;
                    if sub.exists() {
                        fs::remove_dir(sub)?;
                    }
                }
                fs::remove_dir(&target)?;
                sync_dir(target.parent().ok_or("Нет родительской папки")?)?;
            }
        }
        retire(&staging, &folder, id, &mut hook)?;
        recovered += 1;
        hook("recovered");
    }
    Ok(recovered)
}
