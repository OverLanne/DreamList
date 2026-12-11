//! Streaming ZIP snapshots of physical library paths, including both layout versions.
use super::exchange::Progress;
use super::{media_assets, transaction::Result};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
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

pub(super) fn create(root: &Path, target: &Path) -> Result<()> {
    create_with(root, target, None)
}
pub(super) fn create_with(root: &Path, target: &Path, progress: Option<&Progress>) -> Result<()> {
    let previews = media_assets::previews(root)?;
    let output = File::options().write(true).create_new(true).open(target)?;
    let mut zip = ZipWriter::new(BufWriter::new(output));
    let mut entries = Vec::new();
    if let Some(p) = progress {
        p.start("Подготовка архива", 0)?;
    }
    collect(root, root, &previews, &mut entries, progress)?;
    let files = entries.iter().filter(|(_, size)| size.is_some()).count();
    if let Some(p) = progress {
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
            let bytes = if let Some(p) = progress {
                p.copy(&mut input, &mut zip, true)?
            } else {
                io::copy(&mut input, &mut zip)?
            };
            if bytes != length {
                return Err(format!("Размер файла изменился при архивации: {relative}").into());
            }
            done += 1;
            if let Some(p) = progress {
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
    progress: Option<&Progress>,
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
        if let Some(p) = progress {
            p.check()?;
        }
        if kind.is_dir() {
            result.push((relative.to_owned(), None));
            collect(root, &path, previews, result, progress)?;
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
pub(super) fn verify(source: &Path) -> Result<(String, Option<String>)> {
    verify_with(source, None)
}
pub(super) fn verify_with(
    source: &Path,
    progress: Option<&Progress>,
) -> Result<(String, Option<String>)> {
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
            let read = if let Some(p) = progress {
                p.copy(entry, &mut digest, true)?
            } else {
                io::copy(entry, &mut digest)?
            };
            *output = Some(format!("{:x}", digest.finalize()));
            read
        } else {
            if let Some(p) = progress {
                p.copy(entry, io::sink(), true)?
            } else {
                io::copy(entry, &mut io::sink())?
            }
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
