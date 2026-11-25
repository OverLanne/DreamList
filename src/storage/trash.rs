//! Durable same-volume directory moves. Persisted intent is replayed before any index/read.
use super::{
    library::Library,
    transaction::{self, Result, WriteFile, checked_path, hash},
};
use crate::domain::{
    ids::{CardId, LibraryId},
    model::{CardManifest, SavedCard},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    path::Path,
};
const JOURNAL: &str = ".dreamlist/move.json";
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Trash,
    Restore,
    Purge,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    version: u32,
    library: LibraryId,
    card: CardId,
    action: Action,
    manifest_hash: String,
    #[serde(default)]
    deleted_at: Option<chrono::DateTime<chrono::Utc>>,
}
#[derive(Debug)]
pub struct Outcome {
    pub cleanup_pending: bool,
    pub index_error: Option<String>,
}
fn paths(intent: &Intent) -> (String, String) {
    let id = intent.card;
    match intent.action {
        Action::Trash => (id.to_string(), format!(".dreamlist/trash/{id}")),
        Action::Restore => (format!(".dreamlist/trash/{id}"), id.to_string()),
        Action::Purge => (
            format!(".dreamlist/trash/{id}"),
            format!(".dreamlist/purge/{id}"),
        ),
    }
}
fn verify(root: &Path, relative: &str, intent: &Intent) -> Result<CardManifest> {
    let bytes = fs::read(checked_path(root, &format!("{relative}/card.json"))?)?;
    let manifest: CardManifest = serde_json::from_slice(&bytes)?;
    manifest.validate()?;
    if manifest.id != intent.card || hash(&bytes) != intent.manifest_hash {
        return Err("Карточка операции корзины изменена извне".into());
    }
    Ok(manifest)
}
fn restore_conflicts(root: &Path, restored: &CardManifest) -> Result<()> {
    for entry in fs::read_dir(super::layout::notes(root)?)? {
        let entry = entry?;
        let Ok(id) = entry.file_name().to_string_lossy().parse::<CardId>() else {
            continue;
        };
        let manifest: CardManifest =
            serde_json::from_slice(&fs::read(checked_path(root, &format!("{id}/card.json"))?)?)?;
        manifest.validate()?;
        if manifest.number == restored.number || manifest.id == restored.id {
            return Err("ID или номер восстанавливаемой карточки уже занят".into());
        }
    }
    Ok(())
}
#[cfg(target_os = "macos")]
pub(super) fn rename_exclusive(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::{
        ffi::{CString, c_char},
        os::unix::ffi::OsStrExt,
    };
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> i32;
    }
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // Darwin RENAME_EXCL, verified against the target SDK: no overwrite even in the check/rename gap.
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), 0x00000004) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
#[cfg(not(target_os = "macos"))]
pub(super) fn rename_exclusive(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Exclusive directory move requires the macOS backend",
    ))
}
fn unlink_purged_card(root: &Path, target: CardId) -> Result<()> {
    let mut files = Vec::new();
    let mut expected = HashMap::new();
    for prefix in ["", ".dreamlist/trash/"] {
        let folder = if prefix.is_empty() {
            super::layout::notes(root)?
        } else {
            checked_path(root, ".dreamlist/trash")?
        };
        if !folder.exists() {
            continue;
        }
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let Ok(id) = entry.file_name().to_string_lossy().parse::<CardId>() else {
                continue;
            };
            if id == target {
                continue;
            }
            let path = format!("{prefix}{id}/card.json");
            let bytes = fs::read(checked_path(root, &path)?)?;
            let mut manifest: CardManifest = serde_json::from_slice(&bytes)?;
            if !manifest.outgoing.contains(&target) {
                continue;
            }
            if manifest.id != id {
                return Err("ID карточки не совпадает с именем папки".into());
            }
            manifest.outgoing.retain(|id| *id != target);
            manifest.revision = manifest
                .revision
                .next()
                .ok_or("Ревизии карточки исчерпаны")?;
            manifest.updated_at = chrono::Utc::now().max(manifest.updated_at);
            manifest.validate()?;
            expected.insert(path.clone(), Some(hash(&bytes)));
            files.push(WriteFile {
                path,
                bytes: serde_json::to_vec_pretty(&manifest)?,
            });
        }
    }
    if !files.is_empty() {
        transaction::commit_checked(root, files, &expected, |_| {})?;
        transaction::recover(root, |_| {})?;
    }
    Ok(())
}

fn replay(root: &Path, intent: &Intent, hook: &mut impl FnMut(&str)) -> Result<()> {
    let (source, target) = paths(intent);
    let from = checked_path(root, &source)?;
    let to = checked_path(root, &target)?;
    if from.exists() && to.exists() {
        return Err("Обе папки операции корзины существуют; перезапись запрещена".into());
    }
    if from.exists() {
        let manifest = verify(root, &source, intent)?;
        if intent.action == Action::Restore {
            restore_conflicts(root, &manifest)?;
        }
        let parent = to.parent().ok_or("Нет папки назначения")?;
        fs::create_dir_all(parent)?;
        File::open(parent.parent().ok_or("Нет родительской папки")?)?.sync_all()?;
        rename_exclusive(&from, &to)?;
        File::open(from.parent().ok_or("Нет исходной папки")?)?.sync_all()?;
        File::open(parent)?.sync_all()?;
        hook("renamed");
    } else if !to.exists() && intent.action != Action::Purge {
        return Err("Обе папки операции корзины отсутствуют".into());
    }
    if intent.action == Action::Purge {
        unlink_purged_card(root, intent.card)?;
        hook("unlinked");
        // The journal identifies this directory even after an interrupted recursive removal.
        if to.exists() {
            fs::remove_dir_all(&to)?;
            File::open(to.parent().ok_or("Нет папки очистки")?)?.sync_all()?;
        }
        hook("purged");
    } else {
        verify(root, &target, intent)?;
        if let (Action::Trash, Some(date)) = (intent.action, intent.deleted_at) {
            let timestamp = checked_path(root, &format!("{target}/deleted-at.txt"))?;
            let mut file = File::create(timestamp)?;
            std::io::Write::write_all(&mut file, date.to_rfc3339().as_bytes())?;
            file.sync_all()?;
            File::open(&to)?.sync_all()?;
        }
    }
    Ok(())
}
fn retire(root: &Path) -> Result<()> {
    fs::remove_file(checked_path(root, JOURNAL)?)?;
    File::open(checked_path(root, ".dreamlist")?)?.sync_all()?;
    Ok(())
}
pub(super) fn pending(root: &Path) -> Result<bool> {
    Ok(checked_path(root, JOURNAL)?.exists())
}
pub(super) fn recover(root: &Path, library: LibraryId) -> Result<()> {
    let path = checked_path(root, JOURNAL)?;
    if !path.exists() {
        return Ok(());
    }
    let intent: Intent = serde_json::from_slice(&fs::read(path)?)?;
    if intent.version != 1
        || intent.library != library
        || intent.manifest_hash.len() != 64
        || !intent.manifest_hash.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Некорректный журнал корзины".into());
    }
    replay(root, &intent, &mut |_| {})?;
    retire(root)
}
impl Library {
    pub fn trash_cards(&self) -> Result<Vec<SavedCard>> {
        self.ensure_readable()?;
        let path = checked_path(self.root(), ".dreamlist/trash")?;
        if !path.exists() {
            return Ok(vec![]);
        }
        let mut cards = vec![];
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let Ok(id) = entry.file_name().to_string_lossy().parse::<CardId>() else {
                continue;
            };
            cards.push(
                self.read_card_at(id, &format!(".dreamlist/trash/{id}"))?
                    .card()
                    .clone(),
            );
        }
        cards.sort_by_key(|card| std::cmp::Reverse(card.manifest.number));
        Ok(cards)
    }
    pub fn move_card(&mut self, id: CardId, action: Action) -> Result<Outcome> {
        self.move_card_with_hook(id, action, |_| {})
    }
    #[doc(hidden)]
    pub fn move_card_with_hook(
        &mut self,
        id: CardId,
        action: Action,
        hook: impl FnMut(&str),
    ) -> Result<Outcome> {
        self.move_card_inner(id, action, true, hook)
    }

    pub fn purge_cards(&mut self, ids: &[CardId]) -> Option<String> {
        let mut warning = None;
        for &id in ids {
            match self.move_card_inner(id, Action::Purge, false, |_| {}) {
                Ok(outcome) if !outcome.cleanup_pending => {}
                Ok(_) => {
                    warning = Some("Требуется восстановление журнала корзины".to_string());
                    break;
                }
                Err(error) => {
                    warning = Some(error.to_string());
                    break;
                }
            }
        }
        if let Err(error) = self.retry_access() {
            return Some(match warning {
                Some(warning) => format!("{warning}\nИндекс: {error}"),
                None => format!("Индекс: {error}"),
            });
        }
        warning
    }

    fn move_card_inner(
        &mut self,
        id: CardId,
        action: Action,
        rebuild: bool,
        mut hook: impl FnMut(&str),
    ) -> Result<Outcome> {
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        let source = if action == Action::Trash {
            id.to_string()
        } else {
            format!(".dreamlist/trash/{id}")
        };
        let loaded = self.read_card_at(id, &source)?;
        let bytes = fs::read(checked_path(self.root(), &format!("{source}/card.json"))?)?;
        self.check_unchanged_at(&loaded, &source)?;
        let intent = Intent {
            version: 1,
            library: self.manifest().id,
            card: id,
            action,
            manifest_hash: hash(&bytes),
            deleted_at: (action == Action::Trash).then(chrono::Utc::now),
        };
        let (_, target) = paths(&intent);
        if checked_path(self.root(), &target)?.exists() {
            return Err("Папка назначения уже существует".into());
        }
        if action == Action::Restore {
            restore_conflicts(self.root(), &loaded.card().manifest)?;
        }
        transaction::commit_checked(
            self.root(),
            vec![WriteFile {
                path: JOURNAL.into(),
                bytes: serde_json::to_vec_pretty(&intent)?,
            }],
            &HashMap::from([(JOURNAL.into(), None)]),
            |_| {},
        )?;
        transaction::recover(self.root(), |_| {})?;
        hook("intent");
        replay(self.root(), &intent, &mut hook)?;
        let cleanup_pending = retire(self.root()).is_err();
        hook("retired");
        let index_error = if cleanup_pending || !rebuild {
            None
        } else {
            self.rebuild_index().err().map(|error| error.to_string())
        };
        if rebuild {
            self.index_error.clone_from(&index_error);
        }
        Ok(Outcome {
            cleanup_pending,
            index_error,
        })
    }
}

pub fn deleted_at(root: &Path, id: CardId) -> Option<chrono::DateTime<chrono::Utc>> {
    let path = checked_path(root, &format!(".dreamlist/trash/{id}/deleted-at.txt")).ok()?;
    let value = fs::read_to_string(path).ok()?;
    chrono::DateTime::parse_from_rfc3339(value.trim())
        .ok()
        .map(|date| date.to_utc())
}

pub(crate) fn related_manifests(
    root: &Path,
    card: CardId,
    outgoing: &[CardId],
) -> Result<Vec<CardManifest>> {
    let folder = checked_path(root, ".dreamlist/trash")?;
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut related = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(id) = entry.file_name().to_string_lossy().parse::<CardId>() else {
            continue;
        };
        let file = checked_path(root, &format!(".dreamlist/trash/{id}/card.json"))?;
        let manifest: CardManifest = serde_json::from_slice(&fs::read(file)?)?;
        if manifest.id == id && (outgoing.contains(&id) || manifest.outgoing.contains(&card)) {
            related.push(manifest);
        }
    }
    related.sort_by_key(|manifest| manifest.number);
    Ok(related)
}
