//! Streaming ZIP snapshots of physical library paths, including both layout versions.
use super::exchange::Progress;
use super::{media_assets, transaction::Result};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

fn service_file(relative: &str) -> bool {
    const EXCLUDED: &[&str] = &[
        ".dreamlist/lock",
        ".dreamlist/staging",
        super::cinema::review::PATH,
        ".dreamlist/index.sqlite",
        ".dreamlist/index.sqlite-shm",
        ".dreamlist/index.sqlite-wal",
        ".dreamlist/index.sqlite-journal",
        ".dreamlist/compatibility.json",
        ".dreamlist/archives",
    ];
    EXCLUDED.contains(&relative)
}

#[derive(Clone, Copy)]
pub(super) enum Job<'a> {
    Export(&'a Progress),
    Snapshot(&'a AtomicBool),
}

impl Job<'_> {
    fn check(self) -> Result<()> {
        match self {
            Self::Export(progress) => progress.check(),
            Self::Snapshot(cancel) => super::compact::check(cancel),
        }
    }

    pub(super) fn copy(self, mut from: impl io::Read, mut to: impl io::Write) -> Result<u64> {
        if let Self::Export(progress) = self {
            return progress.copy(from, to, true);
        }
        let mut buffer = [0; 65536];
        let mut count = 0;
        loop {
            self.check()?;
            let n = from.read(&mut buffer)?;
            if n == 0 {
                return Ok(count);
            }
            to.write_all(&buffer[..n])?;
            count += n as u64;
        }
    }
}

pub(super) fn create(root: &Path, target: &Path, job: Job<'_>) -> Result<()> {
    job.check()?;
    let previews = media_assets::previews(root)?;
    let output = File::options().write(true).create_new(true).open(target)?;
    let mut zip = ZipWriter::new(BufWriter::new(output));
    let mut entries = Vec::new();
    if let Job::Export(p) = job {
        p.start("Подготовка архива", 0)?;
    }
    collect(root, root, &previews, &mut entries, job)?;
    let files = entries.iter().filter(|(_, size)| size.is_some()).count();
    if let Job::Export(p) = job {
        p.start("Архивация библиотеки", files)?;
        p.set_total_bytes(entries.iter().filter_map(|(_, size)| *size).sum())?;
    }
    let mut done = 0;
    for (relative, length) in entries {
        let options = SimpleFileOptions::default();
        if let Some(length) = length {
            let mut input = File::open(super::transaction::physical_path(root, &relative)?)?;
            zip.start_file(
                &relative,
                options
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(3))
                    .large_file(length >= 4_000_000_000),
            )?;
            let bytes = job.copy(&mut input, &mut zip)?;
            if bytes != length {
                return Err(format!("Размер файла изменился при архивации: {relative}").into());
            }
            done += 1;
            if let Job::Export(p) = job {
                p.record(done)?;
            }
        } else {
            zip.add_directory(relative, options)?;
        }
    }
    let mut output = zip.finish()?;
    io::Write::flush(&mut output)?;
    output.get_ref().sync_all()?;
    Ok(())
}

fn collect(
    root: &Path,
    directory: &Path,
    previews: &HashSet<PathBuf>,
    result: &mut Vec<(String, Option<u64>)>,
    job: Job<'_>,
) -> Result<()> {
    let mut entries = fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_unstable_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let relative = path
            .strip_prefix(root)?
            .to_str()
            .ok_or("Имя файла архива должно быть в UTF-8.")?;
        if service_file(relative) || previews.contains(&path) {
            continue;
        }
        validate_name(relative)?;
        let kind = entry.file_type()?;
        job.check()?;
        if kind.is_dir() {
            result.push((relative.to_owned(), None));
            collect(root, &path, previews, result, job)?;
        } else if kind.is_file() {
            result.push((relative.to_owned(), Some(entry.metadata()?.len())));
        } else {
            return Err(format!("В архив можно добавить только файл или папку: {relative}").into());
        }
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<&Path> {
    let name = name.strip_suffix('/').unwrap_or(name);
    if name.contains(['\\', '\0']) || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err("Недопустимый путь в ZIP-архиве.".into());
    }
    Ok(Path::new(name))
}

pub(super) fn extract(source: &Path, stage: &Path) -> Result<()> {
    visit(source, |relative, entry| {
        let destination = stage.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(destination)?;
        } else {
            fs::create_dir_all(destination.parent().unwrap())?;
            let mut file = File::options()
                .write(true)
                .create_new(true)
                .open(destination)?;
            if io::copy(entry, &mut file)? != entry.size() {
                return Err("Размер извлечённого файла не совпал с архивом.".into());
            }
            file.sync_all()?;
        }
        Ok(())
    })?;
    sync_tree(stage)
}

fn sync_tree(dir: &Path) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            sync_tree(&item.path())?;
        }
    }
    File::open(dir)?.sync_all()?;
    Ok(())
}

/// Read every entry to EOF to check CRC, then validate the library manifests.
pub(super) fn verify(source: &Path, job: Job<'_>) -> Result<(String, Option<String>)> {
    job.check()?;
    let mut library = None;
    let mut cinema = None;
    visit(source, |path, entry| {
        use sha2::{Digest, Sha256};
        let fingerprint = match path.to_str() {
            Some("library.json") => Some(&mut library),
            Some(".dreamlist/titles-catalog.json") => Some(&mut cinema),
            _ => None,
        };
        let len = entry.size();
        let read = if let Some(output) = fingerprint {
            let mut digest = Sha256::new();
            let read = job.copy(entry, &mut digest)?;
            *output = Some(format!("{:x}", digest.finalize()));
            read
        } else {
            job.copy(entry, io::sink())?
        };
        if read != len {
            return Err("Размер файла не совпал с ZIP-архивом.".into());
        }
        Ok(())
    })?;
    Ok((library.ok_or("В архиве отсутствует library.json.")?, cinema))
}

fn visit(
    source: &Path,
    mut read: impl FnMut(&Path, &mut zip::read::ZipFile<'_, File>) -> Result<()>,
) -> Result<()> {
    let mut zip = ZipArchive::new(File::open(source)?)?;
    let mut seen = HashSet::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let path = validate_name(entry.name())?.to_owned();
        if entry.enclosed_name().is_none()
            || entry.is_symlink()
            || !seen.insert(path.clone())
            || service_file(path.to_str().unwrap())
        {
            return Err("Недопустимый файл в ZIP-архиве библиотеки.".into());
        }
        read(&path, &mut entry)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_cancellation_interrupts_a_single_large_entry() {
        use std::sync::atomic::Ordering;
        let cancel = AtomicBool::new(false);
        struct Sink<'a>(&'a AtomicBool);
        impl io::Write for Sink<'_> {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.store(true, Ordering::Relaxed);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut source = &vec![1u8; 131072][..];
        assert!(
            Job::Snapshot(&cancel)
                .copy(&mut source, Sink(&cancel))
                .is_err()
        );
        assert_eq!(source.len(), 65536);
    }
}
