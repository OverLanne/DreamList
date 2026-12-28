//! Read-only inventory and explicit publication of an independent, verified library.
pub(crate) use super::media_quality::Encoding;
use super::transaction::hash_file_checked;
use super::{
    cinema::Title,
    compatibility::{self, ARCHIVES, HISTORY},
    library::Library,
    media_quality::{self, Decision, Edits, Mode, Policies},
    transaction::{Result, hash, physical_path},
};
use crate::domain::{
    ids::{CardId, MediaId},
    model::{CardManifest, MediaKind},
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use std::{io::Write, os::unix::fs::FileExt};

pub const OPTIONS: [[(u32, u8); 4]; 2] = [
    [(0, 0), (1024, 76), (1080, 76), (1280, 78)],
    [(0, 0), (480, 72), (720, 75), (720, 78)],
];
pub const LIMITS: [u64; 5] = [0, 85_000_000, 90_000_000, 95_000_000, 100_000_000];
pub const PRESETS: [[usize; 2]; 5] = [[0, 0], [1, 1], [3, 1], [2, 2], [2, 3]];
pub fn disk(n: u64) -> u64 {
    n.div_ceil(4096) * 4096
}
#[derive(Clone, Debug)]
pub struct Asset {
    policy: Option<Mode>,
    pub path: PathBuf,
    pub label: String,
    pub bytes: u64,
    pub group: usize,
    manifest: PathBuf,
    note: Option<(CardId, MediaId)>,
    digest: String,
}
#[derive(Clone, Debug, Default)]
pub struct Inventory {
    pub root: PathBuf,
    pub sizes: [u64; 3],
    pub counts: [usize; 2],
    pub protected: [usize; 2],
    pub exclusions: Vec<(Asset, &'static str)>,
    pub assets: Vec<Asset>,
    pub(crate) originals: HashSet<usize>,
    files: BTreeMap<PathBuf, (u64, String)>,
    directories: Vec<PathBuf>,
    archive_bytes: u64,
}
pub(crate) fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err("Операция отменена".into())
    } else {
        Ok(())
    }
}
impl Inventory {
    fn walk(&mut self, dir: &Path, cancel: &AtomicBool) -> Result<()> {
        for entry in fs::read_dir(self.root.join(dir))? {
            check(cancel)?;
            let entry = entry?;
            let rel = dir.join(entry.file_name());
            let ty = entry.file_type()?;
            if ty.is_dir() {
                self.directories.push(rel.clone());
                self.walk(&rel, cancel)?;
            } else if ty.is_file() {
                let size = entry.metadata()?.len();
                self.sizes[2] += disk(size);
                if rel.starts_with(ARCHIVES) {
                    self.archive_bytes += disk(size);
                }
                self.files.insert(
                    rel,
                    (size, hash_file_checked(&entry.path(), || check(cancel))?),
                );
            } else {
                return Err(format!(
                    "Нельзя скопировать ссылку или специальный файл {}",
                    rel.display()
                )
                .into());
            }
        }
        Ok(())
    }
    fn add(&mut self, mut asset: Asset, policies: &Policies) -> Result<()> {
        let (bytes, digest) = self
            .files
            .get(&asset.path)
            .ok_or_else(|| format!("Отсутствует файл {}", asset.path.display()))?;
        if !asset.digest.is_empty() && asset.digest != *digest {
            return Err("Контрольная сумма обложки не совпадает".into());
        }
        asset.digest = digest.clone();
        asset.bytes = *bytes;
        self.counts[asset.group] += 1;
        self.sizes[asset.group] += disk(*bytes);
        self.sizes[2] -= disk(*bytes);
        let mode = asset.note.and_then(|(c, m)| policies.get(c, m, digest));
        asset.policy = mode;
        if mode == Some(Mode::Original) && *bytes <= 64 * 1024 * 1024 {
            self.exclusions.push((asset, "Оригинал защищён"));
            self.protected[0] += 1
        } else if mode == Some(Mode::Ineligible) || *bytes > 64 * 1024 * 1024 {
            self.exclusions.push((
                asset,
                if *bytes > 64 * 1024 * 1024 {
                    "Более 64 МБ"
                } else {
                    "Автопроверка исключила файл из сжатия"
                },
            ));
            self.protected[1] += 1
        } else {
            self.assets.push(asset)
        }
        Ok(())
    }
    pub fn scan(root: &Path, cancel: &AtomicBool) -> Result<Self> {
        let mut inv = Self {
            root: fs::canonicalize(root)?,
            ..Self::default()
        };
        inv.walk(Path::new(""), cancel)?;
        inv.directories.sort();
        let policies = Policies::load(&inv.root)?;
        let manifests: Vec<_> = inv
            .files
            .keys()
            .filter(|p| p.ends_with("card.json") || p.ends_with("title.json"))
            .cloned()
            .collect();
        for manifest in manifests {
            check(cancel)?;
            let dir = manifest.parent().unwrap();
            let parent = dir.parent();
            let active_note = parent == Some(Path::new("notes")) || parent == Some(Path::new(""));
            if active_note && manifest.ends_with("card.json") {
                let card: CardManifest =
                    serde_json::from_slice(&fs::read(inv.root.join(&manifest))?)?;
                card.validate()?;
                if dir.file_name() != Some(card.id.to_string().as_ref()) {
                    return Err("Неверный идентификатор заметки".into());
                }
                if card
                    .media
                    .iter()
                    .any(|m| !inv.files.contains_key(&dir.join(&m.path)))
                {
                    return Err(
                        format!("Отсутствует вложение заметки {}", card.number.get()).into(),
                    );
                }
                for media in card
                    .media
                    .into_iter()
                    .filter(|m| m.kind == MediaKind::Photo)
                {
                    inv.add(
                        Asset {
                            policy: None,
                            path: dir.join(media.path),
                            label: media.original_name,
                            group: 0,
                            manifest: manifest.clone(),
                            note: Some((card.id, media.id)),
                            digest: String::new(),
                            bytes: 0,
                        },
                        &policies,
                    )?;
                }
            } else if parent == Some(Path::new("titles")) && manifest.ends_with("title.json") {
                let title: Title = serde_json::from_slice(&fs::read(inv.root.join(&manifest))?)?;
                if !title.cover {
                    continue;
                }
                if dir.file_name() != Some(title.id.to_string().as_ref()) {
                    return Err("Неверный идентификатор фильма".into());
                }
                let path = super::cinema::cover_paths(
                    &inv.root,
                    title.id,
                    false,
                    title.cover_digest.as_deref(),
                )
                .find(|p| p.is_file())
                .ok_or("Не найдена обложка")?;
                inv.add(
                    Asset {
                        policy: None,
                        path: path.strip_prefix(&inv.root)?.to_owned(),
                        label: title.name,
                        group: 1,
                        manifest: manifest.clone(),
                        note: None,
                        digest: title.cover_digest.unwrap_or_default(),
                        bytes: 0,
                    },
                    &policies,
                )?;
            }
        }
        inv.assets.sort_by_key(|a| std::cmp::Reverse(a.bytes));
        Ok(inv)
    }
    // A previous automatic decision applies to the standard optimizer only.
    // The wizard uses different resolutions and thresholds. Keep explicit
    // protection checked and never re-admit files above the read limit.
    pub(crate) fn for_wizard(mut self) -> Self {
        for (asset, reason) in std::mem::take(&mut self.exclusions) {
            if asset.bytes > 64 * 1024 * 1024 {
                self.exclusions.push((asset, reason));
                continue;
            }
            if asset.policy == Some(Mode::Original) {
                self.originals.insert(self.assets.len());
                self.protected[0] -= 1;
            } else {
                self.protected[1] -= 1;
            }
            self.assets.push(asset);
        }
        self
    }
    // Protected entries have separate IDs beyond the range accepted by Plan.
    pub fn asset(&self, id: usize) -> Option<&Asset> {
        self.assets.get(id).or_else(|| {
            self.exclusions
                .get(id.checked_sub(self.assets.len())?)
                .map(|(a, _)| a)
        })
    }
    pub fn read(&self, id: usize) -> Result<Vec<u8>> {
        let a = self.asset(id).ok_or("Файл не найден")?;
        if a.bytes > 64 * 1024 * 1024 {
            return Err("Предпросмотр недоступен для файлов больше 64 МБ".into());
        }
        let bytes = fs::read(physical_path(
            &self.root,
            a.path.to_str().ok_or("Некорректный путь")?,
        )?)?;
        if hash(&bytes) != a.digest {
            return Err("Файл изменился. Откройте мастер заново".into());
        }
        Ok(bytes)
    }
}
pub fn encode(bytes: &[u8], group: usize, profile: usize) -> Result<Encoding> {
    let (edge, q) = OPTIONS[group][profile];
    if edge == 0 {
        return Ok(Encoding::Skipped);
    }
    media_quality::encode_profile(bytes, false, edge, q as f32, false)
}
#[derive(Debug)]
struct Change {
    offset: u64,
    bytes: u64,
    width: u32,
    height: u32,
    digest: String,
}
#[derive(Debug)]
pub struct Plan {
    // One anonymous file avoids deleting hundreds of paths on the UI thread.
    temp: fs::File,
    changes: BTreeMap<usize, Change>,
    skipped: usize,
    rejected_sizes: BTreeMap<usize, u64>,
    pub profiles: [usize; 2],
}
impl Plan {
    pub fn exception_count(&self, inv: &Inventory, keep: &HashSet<usize>) -> usize {
        // Non-beneficial conversions already count once, even if the user
        // also explicitly protects the file or later removes protection.
        inv.exclusions.len()
            + self.skipped
            + keep
                .iter()
                .filter(|&&id| self.has(id) || self.profiles[inv.assets[id].group] == 0)
                .count()
    }
    pub fn rejected_size(&self, id: usize) -> Option<u64> {
        self.rejected_sizes.get(&id).copied()
    }
    pub fn has(&self, id: usize) -> bool {
        self.changes.contains_key(&id)
    }
    pub fn prepare(inv: &Inventory, profiles: [usize; 2], cancel: &AtomicBool) -> Result<Self> {
        let mut plan = Self {
            temp: tempfile::tempfile()?,
            changes: BTreeMap::new(),
            skipped: 0,
            rejected_sizes: BTreeMap::new(),
            profiles,
        };
        let mut offset = 0;
        for (id, a) in inv.assets.iter().enumerate() {
            check(cancel)?;
            if profiles[a.group] == 0 {
                continue;
            }
            let bytes = inv.read(id)?;
            let result = encode(&bytes, a.group, profiles[a.group]);
            let outcome = if matches!(a.policy, Some(Mode::Original | Mode::Ineligible)) {
                // Optional retries cannot block the rest of the copy if the codec
                // cannot process this file. Reads and digest checks still fail hard.
                result.unwrap_or(Encoding::Skipped)
            } else {
                result?
            };
            let out = match outcome {
                Encoding::Smaller(out) => out,
                skip => {
                    if let Encoding::NotSmaller(bytes) = skip {
                        plan.rejected_sizes.insert(id, bytes);
                    }
                    plan.skipped += 1;
                    continue;
                }
            };
            check(cancel)?;
            plan.temp.write_all(&out.bytes)?;
            plan.changes.insert(
                id,
                Change {
                    offset,
                    bytes: out.bytes.len() as u64,
                    width: out.width,
                    height: out.height,
                    digest: hash(&out.bytes),
                },
            );
            offset += out.bytes.len() as u64;
        }
        Ok(plan)
    }
    pub fn prepared(&self, id: usize) -> Result<Vec<u8>> {
        let change = self.changes.get(&id).ok_or("Файл без сжатия")?;
        let mut bytes = vec![0; change.bytes as usize];
        self.temp.read_exact_at(&mut bytes, change.offset)?;
        if hash(&bytes) != change.digest {
            return Err("Временный файл повреждён".into());
        }
        Ok(bytes)
    }
    pub fn extra(&self, inv: &Inventory, id: usize) -> u64 {
        self.changes
            .get(&id)
            .map_or(0, |c| disk(inv.assets[id].bytes) - disk(c.bytes))
    }
    pub fn sizes(&self, inv: &Inventory, keep: &HashSet<usize>) -> [u64; 3] {
        let mut sizes = inv.sizes;
        for (id, c) in &self.changes {
            if !keep.contains(id) {
                let a = &inv.assets[*id];
                sizes[a.group] -= disk(a.bytes) - disk(c.bytes);
            }
        }
        sizes
    }
    fn apply(
        &self,
        root: &Path,
        inv: &Inventory,
        keep: &HashSet<usize>,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let store = root.join(media_quality::STORE);
        let mut policies: BTreeMap<CardId, Edits> = if store.try_exists()? {
            serde_json::from_slice(&fs::read(&store)?)?
        } else {
            BTreeMap::new()
        };
        let mut changed = false;
        for (id, a) in inv.assets.iter().enumerate() {
            if inv.originals.contains(&id)
                && !keep.contains(&id)
                && !self.has(id)
                && let Some((card, media)) = a.note
                && let Some(edits) = policies.get_mut(&card)
                && edits
                    .get(&media)
                    .is_some_and(|e| e.mode == Mode::Original && e.hash == a.digest)
            {
                edits.remove(&media);
                changed = true;
            }
            if (keep.contains(&id) || self.profiles[a.group] == 0)
                && let Some((card, media)) = a.note
                && let Some(decision) = policies.get_mut(&card).and_then(|e| e.get_mut(&media))
                && decision.hash == a.digest
                && (decision.mode == Mode::Compact
                    || decision.mode == Mode::Ineligible && keep.contains(&id))
            {
                decision.mode = Mode::Original;
                changed = true;
            }
        }
        for (&id, c) in &self.changes {
            check(cancel)?;
            if keep.contains(&id) {
                continue;
            }
            let a = &inv.assets[id];
            let src = root.join(&a.path);
            let manifest = root.join(&a.manifest);
            let bytes = self.prepared(id)?;
            let (dest, json) = if let Some((card, media)) = a.note {
                let mut m: CardManifest = serde_json::from_slice(&fs::read(&manifest)?)?;
                let item = m
                    .media
                    .iter_mut()
                    .find(|i| i.id == media)
                    .ok_or("Не найдено вложение")?;
                item.width = c.width;
                item.height = c.height;
                item.path = format!("media/{media}.webp");
                let dest = manifest.parent().unwrap().join(&item.path);
                m.validate()?;
                policies.entry(card).or_default().insert(
                    media,
                    Decision {
                        hash: c.digest.clone(),
                        mode: Mode::Finished,
                    },
                );
                changed = true;
                (dest, serde_json::to_vec_pretty(&m)?)
            } else {
                let mut t: Title = serde_json::from_slice(&fs::read(&manifest)?)?;
                t.cover_digest = Some(c.digest.clone());
                (
                    src.with_file_name(format!("cover-{}.webp", c.digest)),
                    serde_json::to_vec_pretty(&t)?,
                )
            };
            if src != dest && dest.try_exists()? {
                return Err("Путь сжатого файла уже занят".into());
            }
            fs::write(&dest, bytes)?;
            if hash_file_checked(&dest, || check(cancel))? != c.digest {
                return Err("Ошибка проверки изображения".into());
            }
            fs::write(manifest, json)?;
            if src != dest {
                fs::remove_file(src)?
            }
        }
        if changed {
            fs::write(store, serde_json::to_vec(&policies)?)?
        }
        Ok(())
    }
}
pub fn destination(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    let name = name.trim();
    if matches!(name, "" | "." | "..") || name.contains(['/', ':', '\\', '\0']) || name.len() > 255
    {
        return Err("Укажите допустимое имя новой папки".into());
    }
    let parent = parent.canonicalize()?;
    if !parent.is_dir()
        || parent.starts_with(root)
        || parent
            .ancestors()
            .any(|p| p.join(".dreamlist").is_dir() && p.join("library.json").is_file())
    {
        return Err("Выберите папку вне библиотеки DreamList".into());
    }
    let dest = parent.join(name);
    match fs::symlink_metadata(&dest) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(dest),
        Err(e) => Err(e.into()),
        Ok(_) => Err("Папка уже существует. Укажите другое имя".into()),
    }
}
/// A direct selection of the current library or its exact parent/name pair
/// requires the separate replacement action. Ordinary publish never overwrites.
pub(crate) fn wizard_destination(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    let parent = parent.canonicalize()?;
    if requests_replacement(root, &parent, name) {
        return Ok(root.to_owned());
    }
    destination(root, &parent, name)
}

pub(crate) fn requests_replacement(root: &Path, parent: &Path, name: &str) -> bool {
    root == parent
        || (root.parent() == Some(parent)
            && root.file_name().and_then(|n| n.to_str()) == Some(name.trim()))
}

pub(crate) fn replacement_space(inv: &Inventory) -> u64 {
    // The live ZIP and its verified copy coexist until the atomic swap.
    let payload = inv
        .sizes
        .iter()
        .sum::<u64>()
        .saturating_sub(inv.archive_bytes);
    required(inv).saturating_add(payload.saturating_mul(2))
}

pub fn available(parent: &Path) -> Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(parent.as_os_str().as_bytes())?;
    let mut buf = std::mem::MaybeUninit::uninit();
    // SAFETY: statvfs receives a terminated path and initializes the output on success.
    let stat = unsafe {
        if libc::statvfs(path.as_ptr(), buf.as_mut_ptr()) != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        buf.assume_init()
    };
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}
pub fn required(inv: &Inventory) -> u64 {
    inv.sizes.iter().sum::<u64>()
        + inv
            .files
            .get(Path::new(".dreamlist/index.sqlite"))
            .map_or(0, |f| f.0)
        + 8_000_000
}
pub fn publish(
    inv: &Inventory,
    plan: &Plan,
    keep: &HashSet<usize>,
    dest: &Path,
    limit: u64,
    cancel: &AtomicBool,
) -> Result<u64> {
    check(cancel)?;
    let parent = dest.parent().ok_or("Нет папки назначения")?;
    if destination(
        &inv.root,
        parent,
        dest.file_name()
            .and_then(|s| s.to_str())
            .ok_or("Нет имени")?,
    )? != dest
    {
        return Err("Папка изменилась".into());
    }
    if available(parent)? < required(inv) {
        return Err("Недостаточно свободного места".into());
    }
    let (temp, copy) = stage(inv, plan, keep, parent, cancel)?;
    let size = verified_size(copy.root(), inv, cancel, false)?;
    if limit != 0 && size > limit {
        return Err(format!(
            "После проверки копия занимает {:.2} МБ. Увеличьте лимит или измените качество.",
            size as f64 / 1e6
        )
        .into());
    }
    unchanged(inv, cancel)?;
    super::trash::rename_exclusive(temp.path(), dest)?;
    let _ = temp.keep();
    drop(copy);
    Ok(size)
}

fn copy_checked(source: &Path, target: &Path, cancel: &AtomicBool) -> Result<()> {
    check(cancel)?;
    // Keep copy-on-write on APFS. Other volumes need a cancellable stream.
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let from = std::ffi::CString::new(source.as_os_str().as_bytes())?;
        let to = std::ffi::CString::new(target.as_os_str().as_bytes())?;
        // SAFETY: the buffers stay live and NUL-terminated for the duration of clonefile.
        if unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), 0) } == 0 {
            return Ok(());
        }
    }
    let input = fs::File::open(source)?;
    let output = fs::File::create_new(target)?;
    output.set_permissions(input.metadata()?.permissions())?;
    super::zip_snapshot::Job::Snapshot(cancel).copy(input, output)?;
    Ok(())
}

fn stage(
    inv: &Inventory,
    plan: &Plan,
    keep: &HashSet<usize>,
    parent: &Path,
    cancel: &AtomicBool,
) -> Result<(tempfile::TempDir, Library)> {
    let temp = tempfile::Builder::new()
        .prefix(".dreamlist-copy-")
        .tempdir_in(parent)?;
    let root = temp.path();
    for dir in &inv.directories {
        check(cancel)?;
        fs::create_dir(root.join(dir))?
    }
    for (rel, (_, digest)) in &inv.files {
        check(cancel)?;
        let source = physical_path(&inv.root, rel.to_str().ok_or("Некорректное имя файла")?)?;
        let target = root.join(rel);
        if target.try_exists()? {
            return Err("Имена файлов совпадают на выбранном диске".into());
        }
        copy_checked(&source, &target, cancel)?;
        if hash_file_checked(&target, || check(cancel))? != *digest {
            return Err("Библиотека изменилась. Откройте мастер заново".into());
        }
    }
    plan.apply(root, inv, keep, cancel)?;
    let copy = Library::open(root)?;
    if copy.index_error.is_some() || !copy.diagnostics.is_empty() {
        return Err("Ошибка проверки заметок или индекса".into());
    }
    copy.cinema()?;
    Ok((temp, copy))
}

fn verified_size(
    root: &Path,
    inv: &Inventory,
    cancel: &AtomicBool,
    replacing: bool,
) -> Result<u64> {
    let verified = Inventory::scan(root, cancel)?;
    // Opening the staged library may rebuild its index. Archives, unlike the
    // index, must still be byte-for-byte identical before publication.
    for (path, expected) in &inv.files {
        if (path.starts_with(ARCHIVES) || replacing && path == Path::new(HISTORY))
            && verified.files.get(path) != Some(expected)
        {
            return Err("Архив изменился при проверке новой библиотеки".into());
        }
    }
    if verified.counts != inv.counts {
        return Err("Количество файлов изменилось".into());
    }
    Ok(verified.sizes.iter().sum())
}

fn unchanged(inv: &Inventory, cancel: &AtomicBool) -> Result<()> {
    let current = Inventory::scan(&inv.root, cancel)?;
    if current.files != inv.files || current.directories != inv.directories {
        return Err("Библиотека изменилась во время копирования".into());
    }
    check(cancel)
}

/// Hold the session mutex through publication. The only fallible work after the
/// exchange is removing the retired directory, never opening the new session.
pub(crate) fn replace<T>(
    live: &mut Library,
    inv: &Inventory,
    plan: &Plan,
    keep: &HashSet<usize>,
    cancel: &AtomicBool,
    prepare: impl FnOnce(&Library) -> Result<T>,
) -> Result<(T, u64, Option<String>)> {
    if live.root() != inv.root {
        return Err("Текущая библиотека изменилась".into());
    }
    let parent = inv.root.parent().ok_or("Нет родительской папки")?;
    check(cancel)?;
    if available(parent)? < replacement_space(inv) {
        return Err("Недостаточно места для архива и копии".into());
    }
    unchanged(inv, cancel)?;
    let backup = live.create_backup_checked(cancel)?;
    check(cancel)?;
    // Only the new ZIP and its registry entry may differ from the reviewed source.
    let zip = backup.strip_prefix(&inv.root)?;
    // Extend the original inventory without reordering the plan's asset IDs.
    // stage() verifies every copied byte against these hashes, including the ZIP.
    let mut fresh = inv.clone();
    // Updating the registry also creates the transaction directory if the
    // library was restored without its empty service folders.
    for directory in [ARCHIVES, ".dreamlist/staging"] {
        let path = PathBuf::from(directory);
        if let Err(at) = fresh.directories.binary_search(&path) {
            fresh.directories.insert(at, path);
        }
    }
    let archive_bytes = fs::metadata(&backup)?.len();
    let digest = compatibility::backup_digest(&inv.root, &backup)?;
    fresh.files.insert(zip.to_owned(), (archive_bytes, digest));
    let registry = fs::read(inv.root.join(HISTORY))?;
    fresh
        .files
        .insert(HISTORY.into(), (registry.len() as u64, hash(&registry)));
    fresh.sizes[2] += disk(archive_bytes);
    fresh.archive_bytes += disk(archive_bytes);
    if available(parent)? < required(&fresh) {
        return Err("Для новой библиотеки недостаточно места".into());
    }
    let (temp, candidate) = stage(&fresh, plan, keep, parent, cancel)?;
    if candidate.manifest().id != live.manifest().id {
        return Err("Идентификатор библиотеки изменился".into());
    }
    let loaded = prepare(&candidate)?;
    let size = verified_size(candidate.root(), &fresh, cancel, true)?;
    // The archived original and its registry must survive independently of
    // the old tree even if power is lost immediately after the directory swap.
    for path in [zip, Path::new(HISTORY)] {
        fs::File::open(candidate.root().join(path))?.sync_all()?;
    }
    for dir in [ARCHIVES, ".dreamlist", ""] {
        fs::File::open(candidate.root().join(dir))?.sync_all()?;
    }
    unchanged(&fresh, cancel)?;
    fs::set_permissions(temp.path(), fs::metadata(&inv.root)?.permissions())?;
    check(cancel)?;
    let _retired_lock = live.exchange_with(candidate)?;
    let retired = temp.path().display().to_string();
    if let Err(error) = fs::File::open(parent).and_then(|dir| dir.sync_all()) {
        // Keep the retired folder if the filesystem cannot confirm publication.
        let _ = temp.keep();
        return Ok((
            loaded,
            size.saturating_sub(disk(archive_bytes)),
            Some(format!(
                "Библиотека обновлена. Не удалось подтвердить запись на диск, старая папка сохранена в {retired}: {error}"
            )),
        ));
    }
    // External editors do not observe the DreamList lock. A write to an
    // already scanned file could have raced the final pre-swap walk.
    fresh.root = temp.keep();
    let warning = match unchanged(&fresh, cancel) {
        Err(e) => Some(format!(
            "Библиотека обновлена. Старая папка сохранена в {retired}, проверка перед удалением не завершена: {e}"
        )),
        Ok(()) => fs::remove_dir_all(&fresh.root).err().map(|e| {
            format!(
                "Библиотека обновлена. Не удалось полностью удалить старую папку {retired}: {e}"
            )
        }),
    };
    Ok((loaded, size.saturating_sub(disk(archive_bytes)), warning))
}

#[cfg(test)]
mod tests;
