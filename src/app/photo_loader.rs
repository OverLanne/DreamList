//! One active decoder and one replaceable pending request for validated gallery originals.
use super::import_staging::ImportJob;
use crate::domain::model::MediaKind;
use iced::{Task, futures::channel::oneshot, widget::image::Handle};
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, OnceLock},
};
#[derive(Debug, Clone)]
pub enum Loaded {
    Photo { path: PathBuf, handle: Handle },
    Video { path: PathBuf },
}
struct Job {
    root: Option<PathBuf>,
    kind: MediaKind,
    path: PathBuf,
    _imports: Vec<Arc<ImportJob>>,
    reply: oneshot::Sender<Result<Loaded, String>>,
}
struct Queue {
    pending: Mutex<Option<Job>>,
    wake: Condvar,
}
fn queue() -> &'static Arc<Queue> {
    QUEUE.get_or_init(|| {
        let queue = Arc::new(Queue {
            pending: Mutex::new(None),
            wake: Condvar::new(),
        });
        let worker = queue.clone();
        std::thread::spawn(move || {
            loop {
                let mut pending = worker.pending.lock().unwrap_or_else(|e| e.into_inner());
                while pending.is_none() {
                    pending = worker.wake.wait(pending).unwrap_or_else(|e| e.into_inner());
                }
                let job = pending.take().expect("pending job");
                drop(pending);
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job.root {
                        Some(root) => open(&root, &job.path, job.kind),
                        None => decode(&job.path).map(|handle| Loaded::Photo {
                            path: job.path,
                            handle,
                        }),
                    }))
                    .unwrap_or_else(|_| Err("Не удалось открыть вложение".into()));
                let _ = job.reply.send(result);
            }
        });
        queue
    })
}
fn open(root: &std::path::Path, path: &std::path::Path, kind: MediaKind) -> Result<Loaded, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "Вложение находится вне библиотеки")?
        .to_str()
        .ok_or("Некорректный путь вложения")?;
    let path =
        crate::storage::transaction::checked_path(root, relative).map_err(|e| e.to_string())?;
    if !std::fs::metadata(&path)
        .map_err(|_| "Файл вложения недоступен")?
        .is_file()
    {
        return Err("Вложение не является файлом".into());
    }
    match kind {
        MediaKind::Photo => decode(&path).map(|handle| Loaded::Photo { path, handle }),
        MediaKind::Video => {
            crate::platform::media_probe::video(&path)?;
            Ok(Loaded::Video { path })
        }
    }
}
fn decode(path: &std::path::Path) -> Result<Handle, String> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_rgba8().into_raw(),
    ))
}
pub fn load(
    root: PathBuf,
    path: PathBuf,
    kind: MediaKind,
    imports: Vec<Arc<ImportJob>>,
) -> Task<Result<Loaded, String>> {
    queue_load(Some(root), path, kind, imports)
}

/// The native file picker explicitly provides the source of a draft cover.
pub fn load_selected_photo(path: PathBuf) -> Task<Result<Loaded, String>> {
    queue_load(None, path, MediaKind::Photo, Vec::new())
}

fn queue_load(
    root: Option<PathBuf>,
    path: PathBuf,
    kind: MediaKind,
    imports: Vec<Arc<ImportJob>>,
) -> Task<Result<Loaded, String>> {
    let (reply, receiver) = oneshot::channel();
    let queue = queue();
    *queue.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Job {
        root,
        kind,
        path,
        _imports: imports,
        reply,
    });
    queue.wake.notify_one();
    Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err("Загрузка заменена новым вложением".into()))
        },
        |result| result,
    )
}
pub fn cancel_pending() {
    if let Some(queue) = QUEUE.get() {
        queue
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
}
// Queue access is initialized lazily only when a photo is requested.
static QUEUE: OnceLock<Arc<Queue>> = OnceLock::new();

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery_rejects_missing_corrupt_outside_and_symlink_originals() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let photo = root.path().join("photo.png");
        image::RgbaImage::from_pixel(8, 4, image::Rgba([1, 2, 3, 255]))
            .save(&photo)
            .unwrap();
        assert!(matches!(
            open(root.path(), &photo, MediaKind::Photo).unwrap(),
            Loaded::Photo { .. }
        ));
        assert!(
            open(
                root.path(),
                &root.path().join("missing.mp4"),
                MediaKind::Video
            )
            .unwrap_err()
            .contains("недоступен")
        );
        let corrupt = root.path().join("corrupt.mp4");
        std::fs::write(&corrupt, b"invalid video").unwrap();
        assert!(open(root.path(), &corrupt, MediaKind::Video).is_err());
        let external = outside.path().join("photo.png");
        std::fs::copy(&photo, &external).unwrap();
        assert!(
            open(root.path(), &external, MediaKind::Photo)
                .unwrap_err()
                .contains("вне библиотеки")
        );
        let link = root.path().join("link.png");
        std::os::unix::fs::symlink(&external, &link).unwrap();
        assert!(open(root.path(), &link, MediaKind::Photo).is_err());
        assert!(external.exists());
    }
}
