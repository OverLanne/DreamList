//! Only the small software pass needs this cache. Never let its renderer
//! synchronously open or decode original covers on the window thread.
use iced::{
    advanced::image::{Handle, Id},
    futures::channel::mpsc::{Receiver, Sender, channel},
};
use std::{
    cell::RefCell,
    collections::{HashSet, VecDeque},
    rc::Rc,
    sync::{Mutex, mpsc},
};

const QUEUE: usize = 12;
const CAPACITY: usize = 96;
type Reply = (Id, Option<Handle>);
static WAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

pub fn preview_updates() -> Receiver<()> {
    let (tx, rx) = channel(1);
    *WAKE.lock().expect("glass notification channel") = Some(tx);
    rx
}

fn thumbnail(source: &Handle) -> Option<Handle> {
    let rgba = iced_tiny_skia::graphics::image::load(source).ok()?;
    let (w, h) = rgba.dimensions();
    let scale = 48. / w.max(h).max(48) as f32;
    let small = image::imageops::thumbnail(
        &rgba,
        (w as f32 * scale).round().max(1.) as u32,
        (h as f32 * scale).round().max(1.) as u32,
    );
    Some(Handle::from_rgba(
        small.width(),
        small.height(),
        small.into_raw(),
    ))
}

pub(super) struct Previews {
    jobs: mpsc::SyncSender<Handle>,
    results: mpsc::Receiver<Reply>,
    pending: HashSet<Id>,
    entries: VecDeque<Reply>,
    remaining: usize,
}

impl Previews {
    pub(super) fn new() -> Self {
        let (jobs, requests) = mpsc::sync_channel::<Handle>(QUEUE);
        let (done, results) = mpsc::sync_channel(QUEUE);
        // On teardown, dropping the receiver cancels remaining work without
        // waiting on disk. A failed spawn just disconnects the queue.
        let _ = std::thread::Builder::new()
            .name("catalog-glass".into())
            .spawn(move || {
                for source in requests {
                    if done.send((source.id(), thumbnail(&source))).is_err() {
                        break;
                    }
                    if let Ok(mut guard) = WAKE.lock()
                        && let Some(tx) = guard.as_mut()
                    {
                        // Coalesce completions. A single frame drains all replies.
                        let _ = tx.try_send(());
                    }
                }
            });
        Self {
            jobs,
            results,
            pending: HashSet::new(),
            entries: VecDeque::new(),
            remaining: 0,
        }
    }

    fn start_frame(&mut self) {
        for reply in self.results.try_iter() {
            self.pending.remove(&reply.0);
            if self.entries.len() == CAPACITY {
                self.entries.pop_front();
            }
            // Remember decode failures too, otherwise invalid files cause a redraw loop.
            self.entries.push_back(reply);
        }
        self.remaining = CAPACITY;
    }

    fn lookup(&mut self, source: &Handle) -> Option<Handle> {
        // A very large display must not rotate more entries than fit forever.
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let id = source.id();
        if let Some(index) = self.entries.iter().position(|(key, _)| *key == id) {
            let hit = self.entries.remove(index)?;
            let image = hit.1.clone();
            self.entries.push_back(hit);
            return image;
        }
        if self.pending.len() < QUEUE
            && !self.pending.contains(&id)
            && self.jobs.try_send(source.clone()).is_ok()
        {
            self.pending.insert(id);
        }
        None
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Rc<RefCell<Previews>>>> = const { RefCell::new(None) };
}

pub(super) fn sample(cache: &Rc<RefCell<Previews>>, draw: impl FnOnce()) {
    cache.borrow_mut().start_frame();
    let previous = ACTIVE.replace(Some(cache.clone()));
    draw();
    ACTIVE.set(previous);
}

// None outside the sampling pass, Some(None) while waiting for a thumbnail.
pub(crate) fn sampled_poster(source: &Handle) -> Option<Option<Handle>> {
    ACTIVE.with_borrow(|cache| {
        cache
            .as_ref()
            .map(|state| state.borrow_mut().lookup(source))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_decode_is_bounded_and_keeps_failures() {
        let cover = Handle::from_rgba(160, 80, vec![255; 160 * 80 * 4]);
        assert!(matches!(
            thumbnail(&cover),
            Some(Handle::Rgba {
                width: 48,
                height: 24,
                ..
            })
        ));
        let invalid = Handle::from_bytes(vec![0; 8]);
        let mut cache = Previews::new();
        cache.start_frame();
        assert!(cache.lookup(&invalid).is_none());
        assert!(cache.lookup(&invalid).is_none());
        assert_eq!(cache.pending.len(), 1);
        let reply = cache
            .results
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert!(reply.1.is_none());
        cache.pending.clear();
        cache.entries.push_back(reply);
        assert!(cache.lookup(&invalid).is_none());
        assert!(cache.pending.is_empty());
    }
}
