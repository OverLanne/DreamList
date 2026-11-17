//! Exclusive library session. Recovery completes before metadata is published.
use super::transaction::{self, Result, WriteFile, checked_path};
use crate::domain::{
    ids::{CardNumber, LibraryId},
    model::{Catalog, LibraryManifest, SCHEMA},
};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
};

pub struct Library {
    root: PathBuf,
    // Ownership keeps the OS lock alive; a stale pathname alone never locks it.
    _lock: File,
    pub(super) manifest: LibraryManifest,
    pub(super) catalog: Catalog,
}
impl Library {
    /// Initialize only an empty directory; never replace an existing library.
    pub fn create(path: &Path) -> Result<Self> {
        fs::create_dir_all(path)?;
        let root = fs::canonicalize(path)?;
        let lock = Self::lock(&root)?;
        for entry in fs::read_dir(&root)? {
            if entry?.file_name() != ".dreamlist" {
                return Err("Папка для новой библиотеки должна быть пустой".into());
            }
        }
        for entry in fs::read_dir(root.join(".dreamlist"))? {
            if entry?.file_name() != "lock" {
                return Err(
                    "В папке уже есть служебные данные; откройте существующую библиотеку".into(),
                );
            }
        }
        let manifest = LibraryManifest {
            version: SCHEMA,
            id: LibraryId::new(),
            next_number: CardNumber::new(1).unwrap(),
        };
        let catalog = Catalog::default();
        transaction::commit(
            &root,
            vec![
                WriteFile {
                    path: "library.json".into(),
                    bytes: serde_json::to_vec_pretty(&manifest)?,
                },
                WriteFile {
                    path: ".dreamlist/catalog.json".into(),
                    bytes: serde_json::to_vec_pretty(&catalog)?,
                },
            ],
            |_| {},
        )?;
        Ok(Self {
            root,
            _lock: lock,
            manifest,
            catalog,
        })
    }
    pub fn open(path: &Path) -> Result<Self> {
        let root = fs::canonicalize(path)?;
        // Refuse arbitrary directories before creating any service files.
        if !checked_path(&root, ".dreamlist")?.is_dir() {
            return Err("Это не папка библиотеки DreamList".into());
        }
        let lock = Self::lock(&root)?;
        transaction::recover(&root, |_| {})?;
        let manifest: LibraryManifest =
            serde_json::from_slice(&fs::read(checked_path(&root, "library.json")?)?)?;
        manifest.validate()?;
        let catalog: Catalog =
            serde_json::from_slice(&fs::read(checked_path(&root, ".dreamlist/catalog.json")?)?)?;
        catalog.validate()?;
        Ok(Self {
            root,
            _lock: lock,
            manifest,
            catalog,
        })
    }
    fn lock(root: &Path) -> Result<File> {
        let service = checked_path(root, ".dreamlist")?;
        if !service.exists() {
            fs::create_dir(&service)?;
            File::open(root)?.sync_all()?;
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(checked_path(root, ".dreamlist/lock")?)?;
        lock.try_lock()
            .map_err(|e| format!("Библиотека недоступна для исключительной записи: {e}"))?;
        File::open(service)?.sync_all()?;
        Ok(lock)
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn manifest(&self) -> &LibraryManifest {
        &self.manifest
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
}
