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
    root: PathBuf,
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
                cleanup_owned(&root, &directory);
                return Err(crate::storage::errors::describe(&*error));
            }
        };
        Ok(Self {
            root,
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
            owner
                .record(id)
                .map_err(|e| crate::storage::errors::describe(&*e))?;
        }
        let destination = self.directory.join(id.to_string());
        let result = (|| -> Result<PreparedFile, String> {
            let mut input = File::open(source).map_err(|e| crate::storage::errors::describe(&e))?;
            let before = input
                .metadata()
                .map_err(|e| crate::storage::errors::describe(&e))?;
            if !before.is_file() {
                return Err("Вложение должно быть обычным файлом".into());
            }
            let modified = before
                .modified()
                .map_err(|e| crate::storage::errors::describe(&e))?;
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&destination)
                .map_err(|e| crate::storage::errors::describe(&e))?;
            let (copied, sha256) =
                copy_stream(&mut input, &mut output, before.len(), cancel, &mut progress)?;
            let after = input
                .metadata()
                .map_err(|e| crate::storage::errors::describe(&e))?;
            if after.len() != before.len()
                || after
                    .modified()
                    .map_err(|e| crate::storage::errors::describe(&e))?
                    != modified
            {
                return Err("Исходный файл изменился во время импорта".into());
            }
            if cancel.load(Ordering::Acquire) {
                return Err("Импорт отменён".into());
            }
            output
                .sync_all()
                .map_err(|e| crate::storage::errors::describe(&e))?;
            Ok(PreparedFile {
                path: destination.clone(),
                original_name: source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                bytes: copied,
                sha256,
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
        cleanup_owned(&self.root, &self.directory);
    }
}

fn cleanup_owned(root: &Path, directory: &Path) {
    let Some(relative) = directory
        .strip_prefix(root)
        .ok()
        .and_then(|path| path.to_str())
    else {
        return;
    };
    if let Ok(path) = checked_path(root, relative) {
        let _ = fs::remove_dir_all(path);
    }
}
fn copy_stream(
    input: &mut impl Read,
    output: &mut impl Write,
    size: u64,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64, u64),
) -> Result<(u64, String), String> {
    let mut buffer = [0u8; 64 * 1024];
    let mut hash = Sha256::new();
    let mut copied = 0u64;
    progress(0, size);
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("Импорт отменён".into());
        }
        let count = input
            .read(&mut buffer)
            .map_err(|e| crate::storage::errors::describe(&e))?;
        if count == 0 {
            break;
        }
        if copied.saturating_add(count as u64) > size {
            return Err("Источник изменился во время копирования".into());
        }
        output
            .write_all(&buffer[..count])
            .map_err(|e| crate::storage::errors::describe(&e))?;
        hash.update(&buffer[..count]);
        copied += count as u64;
        progress(copied, size);
    }
    if copied != size {
        return Err("Источник изменился во время копирования".into());
    }
    Ok((copied, format!("{:x}", hash.finalize())))
}
#[cfg(test)]
mod tests {
    use super::*;
    struct FullAfter {
        bytes: Vec<u8>,
        limit: usize,
    }
    impl Write for FullAfter {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            if self.bytes.len() >= self.limit {
                return Err(std::io::ErrorKind::StorageFull.into());
            }
            let count = data.len().min(self.limit - self.bytes.len());
            self.bytes.extend_from_slice(&data[..count]);
            Ok(count)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn storage_full_stops_stream_without_reporting_a_complete_attachment() {
        let original = vec![17u8; 200_000];
        let mut input = std::io::Cursor::new(&original);
        let mut output = FullAfter {
            bytes: vec![],
            limit: 70_000,
        };
        let mut progress = vec![];
        let error = copy_stream(
            &mut input,
            &mut output,
            original.len() as u64,
            &AtomicBool::new(false),
            &mut |done, _| progress.push(done),
        )
        .unwrap_err();
        assert!(error.contains("недостаточно"));
        assert_eq!(output.bytes.len(), 70_000);
        assert_eq!(progress.last(), Some(&65_536));
        assert_eq!(input.get_ref().as_slice(), original.as_slice());
    }
}
