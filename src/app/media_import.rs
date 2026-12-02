//! One bounded import worker; cancellation discards the complete operation.
use super::{
    import_staging::{ImportJob, PreparedFile},
    media_decode::decode,
};
use crate::domain::model::Media;
use iced::{
    Task,
    futures::{SinkExt, channel::mpsc::channel},
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
#[derive(Debug, Clone)]
pub struct Attachment {
    pub media: Media,
    pub source: PreparedFile,
    pub poster: Option<Vec<u8>>,
    pub quality: Option<crate::storage::media_quality::Candidate>,
}
#[derive(Debug, Clone)]
pub struct Report {
    pub job: Arc<ImportJob>,
    pub attachments: Vec<Attachment>,
    pub failures: Vec<(String, String)>,
}
#[derive(Debug, Clone)]
pub enum Event {
    Progress {
        name: String,
        index: usize,
        total: usize,
        bytes: u64,
        size: u64,
    },
    Finished(Result<Report, String>),
}
pub fn run(root: PathBuf, paths: Vec<PathBuf>, cancel: Arc<AtomicBool>) -> Task<Event> {
    let (mut sender, receiver) = channel(1);
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Result<Report, String> {
                prepare(&root, paths, &cancel, |event| {
                    let _ = sender.try_send(event);
                })
            },
        ))
        .unwrap_or_else(|_| Err("Импорт не удалось завершить".into()));
        let _ = iced::futures::executor::block_on(sender.send(Event::Finished(result)));
    });
    Task::run(receiver, |event| event)
}

fn prepare(
    root: &std::path::Path,
    paths: Vec<PathBuf>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Event),
) -> Result<Report, String> {
    let mut job = ImportJob::new(root, paths.len())?;
    let mut attachments = vec![];
    let mut failures = vec![];
    let total = paths.len();
    for (index, path) in paths.into_iter().enumerate() {
        if cancel.load(Ordering::Acquire) {
            return Err("Импорт отменён".into());
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut last = Instant::now() - Duration::from_secs(1);
        let prepared = job
            .copy_source(&path, cancel, |bytes, size| {
                if last.elapsed() >= Duration::from_millis(50) || bytes == size {
                    progress(Event::Progress {
                        name: name.clone(),
                        index: index + 1,
                        total,
                        bytes,
                        size,
                    });
                    last = Instant::now();
                }
            })
            .cloned();
        let decoded = prepared.and_then(|source| {
            decode(&source).map(|decoded| {
                use crate::storage::media_quality::{self, Candidate};
                let quality = if decoded.media.kind == crate::domain::model::MediaKind::Photo
                    && media_quality::supports_size(source.bytes)
                {
                    std::fs::read(&source.path)
                        .ok()
                        .and_then(|bytes| media_quality::compact(&bytes, false).ok().flatten())
                        .map(|encoded| {
                            Candidate::from_encoded(
                                None,
                                decoded.media.clone(),
                                source.sha256.clone(),
                                source.bytes,
                                encoded,
                                decoded
                                    .poster
                                    .clone()
                                    .map(iced::widget::image::Handle::from_bytes),
                            )
                        })
                } else {
                    None
                };
                Attachment {
                    media: decoded.media,
                    source,
                    poster: decoded.poster,
                    quality,
                }
            })
        });
        match decoded {
            Ok(attachment) => attachments.push(attachment),
            Err(error) => failures.push((name, error)),
        }
        if cancel.load(Ordering::Acquire) {
            return Err("Импорт отменён".into());
        }
    }
    Ok(Report {
        job: Arc::new(job),
        attachments,
        failures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn png(path: &std::path::Path) {
        image::RgbaImage::from_pixel(4, 3, image::Rgba([12, 24, 48, 255]))
            .save_with_format(path, image::ImageFormat::Png)
            .unwrap();
    }
    #[test]
    fn mixed_batch_reports_each_failure_keeps_sources_and_releases_staging() {
        let root = tempfile::tempdir().unwrap();
        let sources = tempfile::tempdir().unwrap();
        let photo = sources.path().join("wrong-extension.txt");
        png(&photo);
        let broken = sources.path().join("broken.png");
        fs::write(&broken, b"invalid image").unwrap();
        let missing = sources.path().join("missing.mp4");
        let report = prepare(
            root.path(),
            vec![photo.clone(), broken.clone(), missing],
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(report.attachments.len(), 1);
        assert_eq!(report.failures.len(), 2);
        assert_eq!(report.failures[0].0, "broken.png");
        assert_eq!(report.failures[1].0, "missing.mp4");
        assert_eq!(
            report.attachments[0].media.original_name,
            "wrong-extension.txt"
        );
        let staged = report.attachments[0].source.path.clone();
        assert_eq!(fs::read(&staged).unwrap(), fs::read(&photo).unwrap());
        drop(report);
        assert!(!staged.exists());
        assert!(photo.exists() && broken.exists());
    }
    #[test]
    fn reusing_a_source_path_keeps_distinct_note_attachments_and_previews() {
        let root = tempfile::tempdir().unwrap();
        let sources = tempfile::tempdir().unwrap();
        let source = sources.path().join("600x900.png");
        let mut state = super::super::media_state::MediaState::default();
        let mut snapshots = Vec::new();
        for color in [[12, 24, 48, 255], [48, 24, 12, 255]] {
            image::RgbaImage::from_pixel(4, 3, image::Rgba(color))
                .save(&source)
                .unwrap();
            let report = prepare(
                root.path(),
                vec![source.clone()],
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap();
            assert!(state.apply(report).is_empty());
            snapshots.push(fs::read(&source).unwrap());
        }
        fs::remove_file(&source).unwrap();
        let [first, second] = state.items.as_slice() else {
            panic!("both attachments must be present");
        };
        assert_eq!(first.original_name, second.original_name);
        assert_ne!(first.id, second.id);
        assert_ne!(first.path, second.path);
        assert_ne!(
            state.posters[&first.id].id(),
            state.posters[&second.id].id()
        );
        for (item, expected) in state.items.iter().zip(snapshots) {
            let crate::storage::card::MediaPayload::File {
                source, preview, ..
            } = &state.payloads[&item.id]
            else {
                panic!("the original must be staged");
            };
            assert_eq!(fs::read(source).unwrap(), expected);
            let preview = image::load_from_memory(preview.as_ref().unwrap())
                .unwrap()
                .into_rgba8();
            let expected = image::load_from_memory(&expected).unwrap().into_rgba8();
            assert_eq!(preview.dimensions(), expected.dimensions());
            assert!(
                preview
                    .as_raw()
                    .iter()
                    .zip(expected.as_raw())
                    .all(|(actual, expected)| actual.abs_diff(*expected) <= 5),
                "preview colors must match the selected original within WebP quantization"
            );
        }
    }

    #[test]
    fn cancelling_during_copy_discards_whole_operation() {
        let root = tempfile::tempdir().unwrap();
        let sources = tempfile::tempdir().unwrap();
        let path = sources.path().join("photo.png");
        png(&path);
        let cancel = AtomicBool::new(false);
        let result = prepare(root.path(), vec![path.clone()], &cancel, |_| {
            cancel.store(true, Ordering::Release)
        });
        assert!(result.unwrap_err().contains("отменён"));
        assert_eq!(
            fs::read_dir(root.path().join(".dreamlist/imports"))
                .unwrap()
                .count(),
            0
        );
        assert!(path.exists());
    }
}
