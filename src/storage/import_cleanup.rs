//! Remove abandoned import copies only with a validated ownership record after transaction recovery.
use super::{
    index::Diagnostic,
    transaction::{Result, checked_path},
};
use crate::domain::{ids::LibraryId, model::LibraryManifest};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    version: u32,
    library: LibraryId,
    job: Uuid,
    files: Vec<Uuid>,
}
#[derive(Debug)]
pub(crate) struct Ownership {
    directory: PathBuf,
    marker: Marker,
}
impl Ownership {
    pub fn new(root: &Path, directory: &Path) -> Result<Option<Self>> {
        let path = checked_path(root, "library.json")?;
        if !path.exists() {
            return Ok(None);
        } // Low-level standalone import probes have no library.
        let manifest: LibraryManifest = serde_json::from_slice(&fs::read(path)?)?;
        manifest.validate()?;
        let job = directory
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Некорректная папка импорта")?
            .parse()?;
        let owner = Self {
            directory: directory.to_owned(),
            marker: Marker {
                version: 1,
                library: manifest.id,
                job,
                files: vec![],
            },
        };
        owner.write()?;
        Ok(Some(owner))
    }
    fn write(&self) -> Result<()> {
        let temporary = self.directory.join(".ownership.tmp");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| -> Result<()> {
            file.write_all(&serde_json::to_vec(&self.marker)?)?;
            file.sync_all()?;
            fs::rename(&temporary, self.directory.join(".import.json"))?;
            File::open(&self.directory)?.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
    pub fn record(&mut self, file: Uuid) -> Result<()> {
        self.marker.files.push(file);
        self.write()
    }
}
pub(super) fn run(root: &Path, library: LibraryId) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];
    let result = (|| -> Result<()> {
        let directory = checked_path(root, ".dreamlist/imports")?;
        if !directory.exists() {
            return Ok(());
        }
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(job) = name.parse::<Uuid>() else {
                continue;
            };
            let relative = format!(".dreamlist/imports/{name}");
            let result = (|| -> Result<()> {
                let folder = checked_path(root, &relative)?;
                let marker_path = checked_path(root, &format!("{relative}/.import.json"))?;
                if !marker_path.exists() {
                    return Err("Нет подтверждения принадлежности; папка сохранена".into());
                }
                let marker: Marker = serde_json::from_slice(&fs::read(marker_path)?)?;
                let files: HashSet<_> = marker.files.iter().copied().collect();
                if marker.version != 1
                    || marker.library != library
                    || marker.job != job
                    || files.len() != marker.files.len()
                {
                    return Err("Некорректное подтверждение принадлежности импорта".into());
                }
                let mut paths = vec![];
                for entry in fs::read_dir(&folder)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let known = name == ".import.json"
                        || name == ".ownership.tmp"
                        || name.parse::<Uuid>().is_ok_and(|id| files.contains(&id));
                    if !known || !entry.file_type()?.is_file() {
                        return Err("Неизвестный файл импорта сохранён вместе с папкой".into());
                    }
                    paths.push(entry.path());
                }
                // All paths are validated before any removal. The record is retired last.
                paths.sort_by_key(|path| path.file_name().is_some_and(|v| v == ".import.json"));
                for path in paths {
                    fs::remove_file(path)?;
                }
                fs::remove_dir(&folder)?;
                File::open(folder.parent().ok_or("Нет папки импортов")?)?.sync_all()?;
                Ok(())
            })();
            if let Err(error) = result {
                diagnostics.push(Diagnostic {
                    path: relative,
                    reason: format!("Очистка импорта отложена: {error}"),
                });
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        diagnostics.push(Diagnostic {
            path: ".dreamlist/imports".into(),
            reason: error.to_string(),
        });
    }
    diagnostics
}
