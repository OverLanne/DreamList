//! One active decoder and one replaceable pending request for full-size photo viewing.
use super::import_staging::ImportJob;
use iced::{Task, futures::channel::oneshot, widget::image::Handle};
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, OnceLock},
};
struct Job {
    path: PathBuf,
    _imports: Vec<Arc<ImportJob>>,
    reply: oneshot::Sender<Result<Handle, String>>,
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
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode(&job.path)))
                        .unwrap_or_else(|_| Err("Не удалось декодировать фото".into()));
                let _ = job.reply.send(result);
            }
        });
        queue
    })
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
pub fn load(path: PathBuf, imports: Vec<Arc<ImportJob>>) -> Task<Result<Handle, String>> {
    let (reply, receiver) = oneshot::channel();
    let queue = queue();
    *queue.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Job {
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
