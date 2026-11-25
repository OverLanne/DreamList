//! Upgrade note directories under the same exclusive lock used by the journals.
use super::{
    transaction::{self, Result, WriteFile, physical_path},
    trash::rename_exclusive,
};
use crate::domain::{
    ids::{CardId, LibraryId},
    model::{CardManifest, LibraryManifest},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    path::{Path, PathBuf},
};

const PLAN: &str = ".dreamlist/layout-migration.json";
const MARKER: &str = ".dreamlist/layout-v2";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    id: CardId,
    trash: bool,
    hash: String,
}
impl Move {
    fn paths(&self) -> (String, String) {
        if self.trash {
            (
                format!(".dreamlist/trash/{}", self.id),
                format!(".dreamlist/trash/notes/{}", self.id),
            )
        } else {
            (self.id.to_string(), format!("notes/{}", self.id))
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    library: LibraryId,
    moves: Vec<Move>,
}

pub(super) fn active(root: &Path) -> Result<bool> {
    Ok(physical_path(root, MARKER)?.try_exists()?)
}
pub(super) fn notes(root: &Path) -> Result<PathBuf> {
    if active(root)? {
        physical_path(root, "notes")
    } else {
        Ok(root.to_owned())
    }
}
pub(super) fn pending(root: &Path) -> Result<bool> {
    Ok(physical_path(root, PLAN)?.try_exists()?)
}
fn write(path: &str, bytes: Vec<u8>) -> WriteFile {
    WriteFile {
        path: path.into(),
        bytes,
    }
}
fn directory(root: &Path, path: &str) -> Result<()> {
    let dir = physical_path(root, path)?;
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
        File::open(dir.parent().unwrap())?.sync_all()?;
    }
    if !dir.is_dir() {
        return Err(format!("Ожидалась папка: {path}").into());
    }
    Ok(())
}
fn build(root: &Path, library: LibraryId) -> Result<Plan> {
    for reserved in ["notes", "titles", ".dreamlist/trash/notes"] {
        if physical_path(root, reserved)?.try_exists()? {
            return Err(format!("Путь для переноса уже занят: {reserved}").into());
        }
    }
    let mut moves = vec![];
    let mut ids = HashSet::new();
    let mut numbers = HashSet::new();
    for trash in [false, true] {
        let dir = if trash {
            physical_path(root, ".dreamlist/trash")?
        } else {
            root.to_owned()
        };
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(id) = name.parse::<CardId>() else {
                continue;
            };
            if name != id.to_string() {
                return Err(format!("Нестандартное имя папки: {name}").into());
            }
            let mut item = Move {
                id,
                trash,
                hash: String::new(),
            };
            let (src, _) = item.paths();
            let file = physical_path(root, &format!("{src}/card.json"))?;
            let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let card: CardManifest = serde_json::from_slice(&bytes)?;
            card.validate()?;
            if card.id != id || !ids.insert(id) || !numbers.insert(card.number) {
                return Err(format!("Конфликт карточки {src}").into());
            }
            item.hash = transaction::hash(&bytes);
            moves.push(item);
        }
    }
    Ok(Plan { library, moves })
}
pub(super) fn migrate(root: &Path, manifest: &mut LibraryManifest) -> Result<()> {
    let plan_path = physical_path(root, PLAN)?;
    if manifest.version == 2 {
        if fs::read(physical_path(root, MARKER)?)? != manifest.id.to_string().as_bytes()
            || !physical_path(root, "notes")?.is_dir()
        {
            return Err("Нарушена структура библиотеки версии 2".into());
        }
        if plan_path.try_exists()? {
            fs::remove_file(plan_path)?;
            File::open(root.join(".dreamlist"))?.sync_all()?;
        }
        return Ok(());
    }
    let plan: Plan = if plan_path.try_exists()? {
        serde_json::from_slice(&fs::read(&plan_path)?)?
    } else {
        if active(root)? {
            return Err("Конфликт версий библиотеки".into());
        }
        let plan = build(root, manifest.id)?;
        transaction::commit(root, vec![write(PLAN, serde_json::to_vec(&plan)?)], |_| {})?;
        plan
    };
    if plan.library != manifest.id {
        return Err("План переноса принадлежит другой библиотеке".into());
    }
    directory(root, "notes")?;
    if plan.moves.iter().any(|m| m.trash) {
        directory(root, ".dreamlist/trash/notes")?
    }
    for m in &plan.moves {
        let (src, dst) = m.paths();
        let from = physical_path(root, &src)?;
        let to = physical_path(root, &dst)?;
        let source = from.try_exists()?;
        if source == to.try_exists()? {
            return Err(format!("Неоднозначный перенос {src} → {dst}").into());
        }
        let path = if source { &src } else { &dst };
        if transaction::hash_file(&physical_path(root, &format!("{path}/card.json"))?)? != m.hash {
            return Err(format!("Карточка изменилась: {path}").into());
        }
        if source {
            rename_exclusive(&from, &to)?;
        }
        File::open(from.parent().unwrap())?.sync_all()?;
        File::open(to.parent().unwrap())?.sync_all()?;
    }
    let mut next = manifest.clone();
    next.version = 2;
    transaction::commit(
        root,
        vec![
            write(MARKER, manifest.id.to_string().into_bytes()),
            write("library.json", serde_json::to_vec_pretty(&next)?),
        ],
        |_| {},
    )?;
    *manifest = next;
    fs::remove_file(plan_path)?;
    File::open(root.join(".dreamlist"))?.sync_all()?;
    Ok(())
}
