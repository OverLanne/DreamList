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

#[derive(Debug, Clone)]
pub struct MigrationRequired {
    pub path: PathBuf,
    pub id: LibraryId,
}
impl std::fmt::Display for MigrationRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Требуется подтверждение переноса: {}",
            self.path.display()
        )
    }
}
impl std::error::Error for MigrationRequired {}

pub struct Library {
    root: PathBuf,
    // Ownership keeps the OS lock alive; a stale pathname alone never locks it.
    _lock: File,
    pub(super) manifest: LibraryManifest,
    pub(super) catalog: Catalog,
    pub index_error: Option<String>,
    pub diagnostics: Vec<super::index::Diagnostic>,
}
impl Library {
    /// Initialize only an empty directory; never replace an existing library.
    pub fn create(path: &Path) -> Result<Self> {
        fs::create_dir_all(path)?;
        let root = fs::canonicalize(path)?;
        for entry in fs::read_dir(&root)? {
            if entry?.file_name() != ".dreamlist" {
                return Err("Папка для новой библиотеки должна быть пустой".into());
            }
        }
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
                WriteFile {
                    path: ".dreamlist/compatibility.json".into(),
                    bytes: super::compatibility::INITIAL_HISTORY.to_vec(),
                },
            ],
            |_| {},
        )?;
        let mut library = Self {
            root,
            _lock: lock,
            manifest,
            catalog,
            index_error: None,
            diagnostics: vec![],
        };
        match library.rebuild_index() {
            Ok(report) => library.diagnostics = report.diagnostics,
            Err(error) => library.index_error = Some(error.to_string()),
        }
        Ok(library)
    }
    pub fn create_for_ui(path: &Path) -> Result<Self> {
        let mut library = Self::create(path)?;
        super::layout::migrate(&library.root, &mut library.manifest)?;
        Ok(library)
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_impl(path, false, None)
    }
    /// UI publishes a partial first page, then performs the full scan on its worker.
    pub fn open_for_ui(path: &Path) -> Result<Self> {
        Self::open_impl(path, true, None)
    }
    pub fn open_with_migration_consent(path: &Path, approved: Option<LibraryId>) -> Result<Self> {
        Self::open_impl(path, true, Some(approved))
    }
    fn open_impl(
        path: &Path,
        reuse_index: bool,
        consent: Option<Option<LibraryId>>,
    ) -> Result<Self> {
        let root = fs::canonicalize(path)?;
        // Refuse arbitrary directories before creating any service files.
        if !checked_path(&root, ".dreamlist")?.is_dir() {
            return Err("Это не папка библиотеки DreamList".into());
        }
        let manifest_path = checked_path(&root, "library.json")?;
        if manifest_path.exists() {
            let manifest: LibraryManifest = serde_json::from_slice(&fs::read(manifest_path)?)?;
            manifest.validate()?;
        }
        let lock = Self::lock(&root)?;
        transaction::recover(&root, |_| {})?;
        let mut manifest: LibraryManifest =
            serde_json::from_slice(&fs::read(checked_path(&root, "library.json")?)?)?;
        manifest.validate()?;
        if let Some(approved) = consent {
            if approved.is_some_and(|id| id != manifest.id) {
                return Err("Выбранная библиотека изменилась. Откройте её снова.".into());
            }
            if manifest.version == 1 && approved.is_none() && !super::layout::pending(&root)? {
                return Err(MigrationRequired {
                    path: root,
                    id: manifest.id,
                }
                .into());
            }
        }
        super::trash::recover(&root, manifest.id)?;
        if reuse_index || manifest.version == 2 || super::layout::pending(&root)? {
            if manifest.version == 1 && !super::layout::pending(&root)? {
                super::compatibility::archive_before_upgrade(&root)?;
            }
            super::layout::migrate(&root, &mut manifest)?;
        }
        let catalog: Catalog =
            serde_json::from_slice(&fs::read(checked_path(&root, ".dreamlist/catalog.json")?)?)?;
        catalog.validate()?;
        super::compatibility::ensure_minimum_version(&root)?;
        let mut library = Self {
            root,
            _lock: lock,
            manifest,
            catalog,
            index_error: None,
            diagnostics: vec![],
        };
        if !reuse_index || !library.cached_index_usable().unwrap_or(false) {
            match library.rebuild_index() {
                Ok(report) => library.diagnostics = report.diagnostics,
                Err(error) => library.index_error = Some(error.to_string()),
            }
        }
        library
            .diagnostics
            .extend(super::media_cleanup::run_all(library.root()));
        library.diagnostics.extend(super::import_cleanup::run(
            library.root(),
            library.manifest.id,
        ));
        Ok(library)
    }
    /// Preserve a complete snapshot before a caller changes the storage schema.
    pub fn archive_before_schema_upgrade(&self) -> Result<PathBuf> {
        self.create_backup()
    }
    /// Register a verified local ZIP, excluding previews and earlier archives.
    pub fn create_backup(&self) -> Result<PathBuf> {
        self.create_backup_checked(&std::sync::atomic::AtomicBool::new(false))
    }
    pub(super) fn create_backup_checked(
        &self,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<PathBuf> {
        self.verify_lock()?;
        transaction::recover(self.root(), |_| {})?;
        self.ensure_readable()?;
        super::compatibility::archive_checked(self.root(), cancel)
    }
    // A pathname can be reused after moving the current library in Finder.
    // A retained file lock then belongs to the old location only.
    fn verify_lock(&self) -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let lock = self._lock.metadata()?;
        let current = fs::symlink_metadata(checked_path(self.root(), ".dreamlist/lock")?)?;
        if (lock.dev(), lock.ino()) != (current.dev(), current.ino())
            || self.root.canonicalize()? != self.root
        {
            return Err("Папка библиотеки изменилась".into());
        }
        Ok(())
    }
    /// Both handles retain their own OS locks across the atomic exchange.
    #[cfg(target_os = "macos")]
    pub(super) fn exchange_with(&mut self, mut staged: Self) -> Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        self.verify_lock()?;
        staged.verify_lock()?;
        let live = std::ffi::CString::new(self.root.as_os_str().as_bytes())?;
        let new = std::ffi::CString::new(staged.root.as_os_str().as_bytes())?;
        // SAFETY: both NUL-terminated buffers outlive the call. Never fall back
        // to two moves: a crash between them would leave the live path missing.
        if unsafe { libc::renamex_np(live.as_ptr(), new.as_ptr(), libc::RENAME_SWAP) } != 0 {
            return Err(format!(
                "Диск не позволил безопасно заменить библиотеку: {}",
                std::io::Error::last_os_error()
            )
            .into());
        }
        std::mem::swap(&mut self.root, &mut staged.root);
        Ok(std::mem::replace(self, staged))
    }
    #[cfg(not(target_os = "macos"))]
    pub(super) fn exchange_with(&mut self, _: Self) -> Result<Self> {
        Err("Замена библиотеки доступна на macOS".into())
    }

    pub(super) fn lock(root: &Path) -> Result<File> {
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

pub enum OpenStatus {
    Ready(Library),
    Unavailable {
        reason: String,
        recovery_pending: bool,
    },
}
impl Library {
    /// UI-facing failure state: never publish a partial read-only snapshot when
    /// recovery needs write access. The caller can retry access or choose a copy.
    pub fn open_status(path: &Path) -> OpenStatus {
        match Self::open(path) {
            Ok(library) => OpenStatus::Ready(library),
            Err(error) => {
                let recovery_pending = fs::canonicalize(path)
                    .ok()
                    .and_then(|root| checked_path(&root, ".dreamlist/staging").ok())
                    .and_then(|p| fs::read_dir(p).ok())
                    .is_some_and(|mut entries| entries.next().is_some());
                OpenStatus::Unavailable {
                    reason: error.to_string(),
                    recovery_pending,
                }
            }
        }
    }
}

impl Library {
    /// Reuse the existing OS lock after access is restored; never create a replacement library.
    pub fn retry_access(&mut self) -> Result<super::index::IndexReport> {
        let before: LibraryManifest =
            serde_json::from_slice(&fs::read(checked_path(self.root(), "library.json")?)?)?;
        before.validate()?;
        if before.id != self.manifest.id {
            return Err("Библиотека заменена извне".into());
        }
        transaction::recover(self.root(), |_| {})?;
        super::trash::recover(self.root(), self.manifest.id)?;
        let manifest: LibraryManifest =
            serde_json::from_slice(&fs::read(checked_path(self.root(), "library.json")?)?)?;
        manifest.validate()?;
        if manifest.id != self.manifest.id {
            return Err("ID библиотеки изменился во время восстановления".into());
        }
        let catalog: crate::domain::model::Catalog = serde_json::from_slice(&fs::read(
            checked_path(self.root(), ".dreamlist/catalog.json")?,
        )?)?;
        catalog.validate()?;
        self.manifest = manifest;
        self.catalog = catalog;
        let report = self.rebuild_index()?;
        self.diagnostics = report.diagnostics.clone();
        self.index_error = None;
        Ok(report)
    }
}
