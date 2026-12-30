//! Stable history for restoring library data across incompatible storage versions.
use super::{
    library::Library,
    media_assets,
    transaction::{self, Result, WriteFile, checked_path},
    zip_snapshot,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use uuid::Uuid;

pub(super) const HISTORY: &str = ".dreamlist/compatibility.json";
pub(super) const INITIAL_HISTORY: &[u8] =
    br#"{"version":1,"min_app_version":"1.1.1","archives":[]}"#;
pub(super) const ARCHIVES: &str = ".dreamlist/archives";
const SUPPORTED_LAYOUT: u32 = 2;
const SUPPORTED_CINEMA: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Format {
    pub layout: u32,
    pub cinema: u32,
}

impl Format {
    fn readable(self) -> bool {
        self.layout <= SUPPORTED_LAYOUT && self.cinema <= SUPPORTED_CINEMA
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    pub id: Uuid,
    pub format: Format,
    pub created_at: DateTime<Utc>,
    pub created_with: String,
    fingerprints: Fingerprints,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zip_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Fingerprints {
    library: String,
    cinema: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RestoreOffer {
    pub root: PathBuf,
    pub archive: Archive,
    pub min_app_version: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct History {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    min_app_version: Option<String>,
    archives: Vec<Archive>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cleanup: Vec<ArchiveFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct ArchiveFile {
    id: Uuid,
    zip: bool,
}

impl Archive {
    fn file(&self) -> ArchiveFile {
        ArchiveFile {
            id: self.id,
            zip: self.zip_sha256.is_some(),
        }
    }
}

impl ArchiveFile {
    fn name(self) -> String {
        if self.zip {
            format!("{}.zip", self.id)
        } else {
            self.id.to_string()
        }
    }

    fn path(self, root: &Path) -> Result<PathBuf> {
        if self.id.is_nil() {
            return Err("Недопустимый идентификатор архива.".into());
        }
        checked_path(root, &format!("{ARCHIVES}/{}", self.name()))
    }
}

#[derive(Debug, Clone)]
pub struct ArchiveInfo {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub created_with: String,
    pub format: Format,
    pub bytes: u64,
    pub zip: bool,
    pub available: bool,
}

#[derive(Debug, Clone)]
pub struct StorageInfo {
    pub library_bytes: u64,
    pub preview_bytes: u64,
    pub cinema_bytes: u64,
    pub archives: Vec<ArchiveInfo>,
}

fn format(root: &Path) -> Result<Format> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let read = |relative| -> Result<Version> {
        Ok(serde_json::from_slice(&fs::read(checked_path(
            root, relative,
        )?)?)?)
    };
    Ok(Format {
        layout: read("library.json")?.version,
        cinema: if checked_path(root, ".dreamlist/titles-catalog.json")?.try_exists()? {
            read(".dreamlist/titles-catalog.json")?.version
        } else {
            0
        },
    })
}

fn fingerprints(root: &Path) -> Result<Fingerprints> {
    let library = transaction::hash_file(&checked_path(root, "library.json")?)?;
    let catalog = checked_path(root, ".dreamlist/titles-catalog.json")?;
    let cinema = catalog
        .try_exists()?
        .then(|| transaction::hash_file(&catalog))
        .transpose()?;
    Ok(Fingerprints { library, cinema })
}

fn matches_archive(root: &Path, archive: &Archive) -> bool {
    format(root).ok() == Some(archive.format)
        && fingerprints(root).ok().as_ref() == Some(&archive.fingerprints)
}

fn history(root: &Path) -> Result<(History, Option<String>)> {
    let path = checked_path(root, HISTORY)?;
    if !path.try_exists()? {
        return Ok((
            History {
                version: 1,
                min_app_version: None,
                archives: Vec::new(),
                cleanup: Vec::new(),
            },
            None,
        ));
    }
    let bytes = fs::read(path)?;
    let history: History = serde_json::from_slice(&bytes)?;
    if history.version != 1 {
        return Err("Эта версия DreamList не поддерживает журнал архивов.".into());
    }
    let mut ids = std::collections::HashSet::new();
    if history
        .archives
        .iter()
        .any(|archive| archive.id.is_nil() || !ids.insert(archive.id))
        || history.cleanup.iter().any(|file| {
            file.id.is_nil()
                || history
                    .archives
                    .iter()
                    .any(|archive| archive.file() == *file)
        })
    {
        return Err("В журнале архива указаны конфликтующие файлы.".into());
    }
    Ok((history, Some(transaction::hash(&bytes))))
}

pub(super) fn ensure_minimum_version(root: &Path) -> Result<()> {
    let (mut history, fingerprint) = history(root)?;
    if history.min_app_version.is_none() && format(root)?.readable() {
        history.min_app_version = Some("1.1.1".into());
        save_history(root, &history, fingerprint)?;
    }
    Ok(())
}

fn save_history(root: &Path, history: &History, fingerprint: Option<String>) -> Result<()> {
    transaction::commit_checked(
        root,
        vec![WriteFile {
            path: HISTORY.into(),
            bytes: serde_json::to_vec_pretty(history)?,
        }],
        &HashMap::from([(HISTORY.into(), fingerprint)]),
        |_| {},
    )?;
    Ok(())
}

fn archive_zip(
    root: &Path,
    source: &Path,
    archive: &mut Archive,
    cancel: &AtomicBool,
) -> Result<PathBuf> {
    let job = zip_snapshot::Job::Snapshot(cancel);
    let folder = checked_path(root, ARCHIVES)?;
    fs::create_dir_all(&folder)?;
    File::open(folder.parent().unwrap())?.sync_all()?;
    let target = ArchiveFile {
        id: archive.id,
        zip: true,
    }
    .path(root)?;
    let temp = folder.join(format!(".preparing-{}.zip", Uuid::new_v4()));
    let result = (|| {
        zip_snapshot::create(source, &temp, job)?;
        let (library, cinema) = zip_snapshot::verify(&temp, job)?;
        if archive.fingerprints != (Fingerprints { library, cinema }) {
            return Err("Архив не совпал с исходной библиотекой.".into());
        }
        let sha = transaction::hash_file_checked(&temp, || super::compact::check(cancel))?;
        // A verified ZIP can survive an interruption before the registry is committed.
        if target.try_exists()? {
            let (library, cinema) = zip_snapshot::verify(&target, job)?;
            if archive.fingerprints != (Fingerprints { library, cinema })
                || transaction::hash_file(&target)? != sha
            {
                return Err("Файл ZIP уже существует и отличается от исходного архива.".into());
            }
        } else {
            super::trash::rename_exclusive(&temp, &target)?;
        }
        File::open(&folder)?.sync_all()?;
        archive.zip_sha256 = Some(sha);
        Ok(target)
    })();
    if temp.exists() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Capture a verified snapshot while the library is locked by its caller.
pub(super) fn archive_before_upgrade(root: &Path) -> Result<PathBuf> {
    archive_checked(root, &AtomicBool::new(false))
}
pub(super) fn archive_checked(root: &Path, cancel: &AtomicBool) -> Result<PathBuf> {
    super::compact::check(cancel)?;

    let (mut history, fingerprint) = history(root)?;
    let mut archive = Archive {
        id: Uuid::new_v4(),
        format: format(root)?,
        created_at: Utc::now(),
        created_with: env!("CARGO_PKG_VERSION").into(),
        fingerprints: fingerprints(root)?,
        zip_sha256: None,
    };
    let target = archive_zip(root, root, &mut archive, cancel)?;
    history.archives.push(archive);
    save_history(root, &history, fingerprint)?;
    Ok(target)
}

pub(super) fn backup_digest(root: &Path, path: &Path) -> Result<String> {
    let (history, _) = history(root)?;
    let archive = history
        .archives
        .last()
        .ok_or("Не найден архив библиотеки")?;
    if archive.file().path(root)? != path {
        return Err("Изменился список архивов".into());
    }
    archive
        .zip_sha256
        .clone()
        .ok_or_else(|| "Не найдена контрольная сумма архива".into())
}

fn finish_cleanup(root: &Path) -> Result<()> {
    let (mut history, fingerprint) = history(root)?;
    if history.cleanup.is_empty() {
        return Ok(());
    }
    for file in &history.cleanup {
        let path = file.path(root)?;
        if !path.try_exists()? {
            continue;
        }
        if file.zip {
            fs::remove_file(&path)?;
        } else {
            fs::remove_dir_all(&path)?;
        }
        File::open(path.parent().unwrap())?.sync_all()?;
    }
    history.cleanup.clear();
    save_history(root, &history, fingerprint)
}

fn directory_bytes(path: &Path, skip: Option<&Path>) -> Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_file() {
        return Ok(meta.len());
    }
    if !meta.is_dir() {
        return Ok(0);
    }
    let mut bytes = 0_u64;
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if Some(path.as_path()) != skip {
            bytes = bytes.saturating_add(directory_bytes(&path, skip)?);
        }
    }
    Ok(bytes)
}

impl Library {
    pub fn storage_info(&self) -> Result<StorageInfo> {
        let root = self.root();
        let (history, _) = history(root)?;
        let mut archives = Vec::with_capacity(history.archives.len());
        for archive in history.archives.into_iter().rev() {
            let file = archive.file();
            let path = file.path(root)?;
            let available = if file.zip {
                path.is_file()
            } else {
                path.is_dir()
            };
            archives.push(ArchiveInfo {
                id: archive.id,
                name: file.name(),
                created_at: archive.created_at,
                created_with: archive.created_with,
                format: archive.format,
                bytes: if available {
                    directory_bytes(&path, None)?
                } else {
                    0
                },
                zip: file.zip,
                available,
            });
        }
        let excluded = checked_path(root, ARCHIVES)?;
        let mut preview_bytes = 0_u64;
        for path in media_assets::previews(root)? {
            match fs::metadata(path) {
                Ok(metadata) => preview_bytes = preview_bytes.saturating_add(metadata.len()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        let mut cinema_bytes = 0_u64;
        for relative in [
            "titles",
            ".dreamlist/trash/titles",
            ".dreamlist/titles-catalog.json",
            ".dreamlist/titles-catalog-v1.json",
            super::cinema::PRIORITIES,
            super::cinema::SEASONS,
            super::cinema::UNIVERSES,
            super::cinema::JOURNAL,
            super::cinema::review::PATH,
        ] {
            let path = checked_path(root, relative)?;
            if path.try_exists()? {
                cinema_bytes = cinema_bytes.saturating_add(directory_bytes(&path, None)?);
            }
        }
        Ok(StorageInfo {
            library_bytes: directory_bytes(root, Some(&excluded))?,
            preview_bytes,
            cinema_bytes,
            archives,
        })
    }

    pub fn clear_previews(&self) -> Result<()> {
        self.remove_previews(|_| true)
    }

    pub(super) fn remove_previews(&self, should_remove: impl Fn(&Path) -> bool) -> Result<()> {
        for path in media_assets::previews(self.root())? {
            if !should_remove(&path) {
                continue;
            }
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub fn prepare_archive_management(&self) -> Result<()> {
        transaction::recover(self.root(), |_| {})?;
        finish_cleanup(self.root())
    }

    pub fn compress_library_archive(&self, id: Uuid) -> Result<()> {
        self.prepare_archive_management()?;
        let root = self.root();
        let (mut history, fingerprint) = history(root)?;
        let archive = history
            .archives
            .iter_mut()
            .find(|archive| archive.id == id)
            .ok_or("Архив больше недоступен.")?;
        let legacy = archive.file();
        if legacy.zip {
            return Ok(());
        }
        let source = legacy.path(root)?;
        if !matches_archive(&source, archive) {
            return Err("Содержимое старого архива изменено или недоступно.".into());
        }
        archive_zip(root, &source, archive, &AtomicBool::new(false))?;
        history.cleanup.push(legacy);
        save_history(root, &history, fingerprint)?;
        finish_cleanup(root)
    }

    /// Delete exactly the archives the user confirmed, even if history has since grown.
    pub fn delete_library_archives(&self, ids: &[Uuid]) -> Result<()> {
        self.prepare_archive_management()?;
        let root = self.root();
        let (mut history, fingerprint) = history(root)?;
        history.archives.retain(|archive| {
            if ids.contains(&archive.id) {
                history.cleanup.push(archive.file());
                false
            } else {
                true
            }
        });
        save_history(root, &history, fingerprint)?;
        finish_cleanup(root)
    }
}

fn release_numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.');
    let release = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(release)
}

pub fn recovery_offer(path: &Path) -> Result<Option<RestoreOffer>> {
    let root = fs::canonicalize(path)?;
    if !checked_path(&root, "library.json")?.try_exists()? {
        return Ok(None);
    }
    let current = format(&root)?;
    if current.readable() {
        return Ok(None);
    }
    let (history, _) = history(&root)?;
    for archive in history
        .archives
        .into_iter()
        .rev()
        .filter(|archive| archive.format.readable())
    {
        if let Ok(source) = archive.file().path(&root)
            && archive.zip_sha256.as_ref().map_or_else(
                || matches_archive(&source, &archive),
                |sha| transaction::hash_file(&source).ok().as_ref() == Some(sha),
            )
        {
            let min_app_version = history.min_app_version.filter(|value| {
                release_numbers(value)
                    .zip(release_numbers(env!("CARGO_PKG_VERSION")))
                    .is_some_and(|(required, running)| required > running)
            });
            return Ok(Some(RestoreOffer {
                root,
                archive,
                min_app_version,
            }));
        }
    }
    Err("Библиотека записана в более новом формате. Подходящего архива для этой версии DreamList не найдено.".into())
}

pub fn restore_copy(offer: &RestoreOffer) -> Result<PathBuf> {
    let _lock = Library::lock(&offer.root)?;
    let latest = recovery_offer(&offer.root)?.ok_or("Библиотека уже доступна в этой версии.")?;
    if latest.archive != offer.archive {
        return Err("Архив изменился. Выберите библиотеку снова.".into());
    }
    let source = latest.archive.file().path(&latest.root)?;
    let parent = latest
        .root
        .parent()
        .ok_or("Папка для восстановления недоступна.")?;
    let name = latest
        .root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("DreamList");
    publish_staged_copy(
        parent,
        &format!("{name} — восстановленная копия"),
        |stage| {
            if latest.archive.zip_sha256.is_some() {
                zip_snapshot::extract(&source, stage)?;
            } else {
                copy_tree(&source, stage, false)?;
            }
            if !matches_archive(stage, &latest.archive) {
                return Err("Восстановленная копия не совпала с архивом.".into());
            }
            Ok(())
        },
    )
}

pub(super) fn publish_copy(
    source: &Path,
    parent: &Path,
    base: &str,
    include_history: bool,
    prepare: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    publish_staged_copy(parent, base, |stage| {
        copy_tree(source, stage, include_history)?;
        prepare(stage)
    })
}

fn publish_staged_copy(
    parent: &Path,
    base: &str,
    prepare: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let stage = parent.join(format!(".dreamlist-copy-{}", Uuid::new_v4()));
    fs::create_dir(&stage)?;
    let result = (|| {
        prepare(&stage)?;
        for number in 1.. {
            let name = if number == 1 {
                base.into()
            } else {
                format!("{base} ({number})")
            };
            let target = parent.join(name);
            match super::trash::rename_exclusive(&stage, &target) {
                Ok(()) => {
                    File::open(parent)?.sync_all()?;
                    return Ok(target);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        unreachable!()
    })();
    if result.is_err() && stage.is_dir() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

fn copy_tree(source: &Path, target: &Path, include_history: bool) -> Result<()> {
    copy_directory(source, target, include_history, false, true)
}

fn copy_directory(
    source: &Path,
    target: &Path,
    include_history: bool,
    service: bool,
    root: bool,
) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if service
            && (matches!(
                name.to_str(),
                Some(
                    "lock"
                        | "staging"
                        | "index.sqlite"
                        | "index.sqlite-shm"
                        | "index.sqlite-wal"
                        | "index.sqlite-journal"
                )
            ) || (!include_history
                && matches!(name.to_str(), Some("compatibility.json" | "archives"))))
        {
            continue;
        }
        let destination = target.join(&name);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&destination)?;
            copy_directory(
                &entry.path(),
                &destination,
                include_history,
                root && name == ".dreamlist",
                false,
            )?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &destination)?;
            File::open(&destination)?.sync_all()?;
        } else {
            return Err(format!(
                "Не удалось скопировать {}: требуется обычный файл или папка.",
                entry.path().display()
            )
            .into());
        }
    }
    File::open(target)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_managed_zips_preserves_other_files_and_live_library() {
        let folder = tempfile::tempdir().unwrap();
        let library = Library::create_for_ui(folder.path()).unwrap();
        let first = library.archive_before_schema_upgrade().unwrap();
        let second = library.archive_before_schema_upgrade().unwrap();
        let foreign = first.parent().unwrap().join("manual.zip");
        fs::write(&foreign, b"unmanaged backup").unwrap();
        let active_manifest = fs::read(folder.path().join("library.json")).unwrap();
        let listed = library.storage_info().unwrap();
        assert_eq!(listed.archives.len(), 2);
        assert!(
            listed
                .archives
                .iter()
                .all(|item| item.zip && item.bytes > 0)
        );

        library
            .delete_library_archives(&[listed.archives[0].id])
            .unwrap();
        assert!(first.is_file() && !second.exists());
        let remaining = library.storage_info().unwrap();
        assert_eq!(remaining.archives.len(), 1);
        library
            .delete_library_archives(&[remaining.archives[0].id])
            .unwrap();
        assert!(!first.exists());
        assert!(library.storage_info().unwrap().archives.is_empty());
        assert_eq!(fs::read(foreign).unwrap(), b"unmanaged backup");
        assert_eq!(
            fs::read(folder.path().join("library.json")).unwrap(),
            active_manifest
        );
    }
}
