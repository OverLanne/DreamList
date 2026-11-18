//! Cancellable, bounded-memory preparation of an attachment batch.
//! A job owns only its UUID directory; dropping it never removes source files.
use crate::storage::transaction::checked_path;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PreparedFile {
    pub path: PathBuf,
    pub original_name: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Debug)]
pub struct ImportJob {
    directory: PathBuf,
    ownership: Option<crate::storage::import_cleanup::Ownership>,
    reserved: usize,
    prepared: Vec<PreparedFile>,
}
impl ImportJob {
    pub fn new(root: &Path, existing: usize, requested: usize) -> Result<Self, String> {
        let free = 20usize.saturating_sub(existing);
        if requested == 0 {
            return Err("Не выбраны файлы".into());
        }
        if existing > 20 || requested > free {
            return Err(format!(
                "Можно добавить ещё {free} вложений; выбрано {requested}"
            ));
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let parent = checked_path(&root, ".dreamlist/imports").map_err(|e| e.to_string())?;
        fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
        let directory = checked_path(&root, &format!(".dreamlist/imports/{}", Uuid::new_v4()))
            .map_err(|e| e.to_string())?;
        fs::create_dir(&directory).map_err(|e| e.to_string())?;
        let ownership = match crate::storage::import_cleanup::Ownership::new(&root, &directory) {
            Ok(owner) => owner,
            Err(error) => {
                let _ = fs::remove_dir_all(&directory);
                return Err(error.to_string());
            }
        };
        Ok(Self {
            directory,
            ownership,
            reserved: requested,
            prepared: vec![],
        })
    }
    pub fn prepared(&self) -> &[PreparedFile] {
        &self.prepared
    }
    pub fn copy_source(
        &mut self,
        source: &Path,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<&PreparedFile, String> {
        if self.prepared.len() >= self.reserved {
            return Err("Лимит пакета уже занят".into());
        }
        let id = Uuid::new_v4();
        if let Some(owner) = &mut self.ownership {
            owner.record(id).map_err(|e| e.to_string())?;
        }
        let destination = self.directory.join(id.to_string());
        let result = (|| -> Result<PreparedFile, String> {
            let mut input = File::open(source).map_err(|e| e.to_string())?;
            let before = input.metadata().map_err(|e| e.to_string())?;
            if !before.is_file() {
                return Err("Вложение должно быть обычным файлом".into());
            }
            let modified = before.modified().map_err(|e| e.to_string())?;
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&destination)
                .map_err(|e| e.to_string())?;
            let mut buffer = [0u8; 64 * 1024];
            let mut hash = Sha256::new();
            let mut copied = 0u64;
            progress(0, before.len());
            loop {
                if cancel.load(Ordering::Acquire) {
                    return Err("Импорт отменён".into());
                }
                let count = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if count == 0 {
                    break;
                }
                output
                    .write_all(&buffer[..count])
                    .map_err(|e| e.to_string())?;
                hash.update(&buffer[..count]);
                copied += count as u64;
                progress(copied, before.len());
            }
            let after = input.metadata().map_err(|e| e.to_string())?;
            if copied != before.len()
                || after.len() != before.len()
                || after.modified().map_err(|e| e.to_string())? != modified
            {
                return Err("Исходный файл изменился во время импорта".into());
            }
            if cancel.load(Ordering::Acquire) {
                return Err("Импорт отменён".into());
            }
            output.sync_all().map_err(|e| e.to_string())?;
            Ok(PreparedFile {
                path: destination.clone(),
                original_name: source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                bytes: copied,
                sha256: format!("{:x}", hash.finalize()),
            })
        })();
        match result {
            Ok(prepared) => {
                self.prepared.push(prepared);
                Ok(self.prepared.last().expect("just pushed"))
            }
            Err(error) => {
                let _ = fs::remove_file(destination);
                Err(error)
            }
        }
    }
}
impl Drop for ImportJob {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
