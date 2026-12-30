//! Visible catalog posters only. Decode outside iced's FIFO, where requests
//! cannot be withdrawn once a file handle has been submitted to the renderer.
use iced::advanced::image::{Handle, Id};
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashSet, VecDeque},
    rc::Rc,
    sync::{Arc, Condvar, Mutex},
};

type Reply = (Id, Option<Handle>);
const RECENT: usize = 64;
const TOP: usize = 16;

#[derive(Default)]
struct Jobs {
    pending: VecDeque<Handle>,
    busy: HashSet<Id>,
    done: Vec<Reply>,
    closed: bool,
}
impl Jobs {
    fn replace(&mut self, wanted: Vec<Handle>) {
        // A completion may have raced the current draw. Do not enqueue it twice.
        self.pending = wanted
            .into_iter()
            .filter(|h| {
                !self.busy.contains(&h.id()) && !self.done.iter().any(|(id, _)| *id == h.id())
            })
            .collect();
    }
}
type Shared = Arc<(Mutex<Jobs>, Condvar)>;

fn decode(source: &Handle) -> Option<Handle> {
    let Handle::Path(_, path) = source else {
        return None;
    };
    let image = super::decode_image(path).ok()?.into_rgba8();
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (440. / w as f32).min(640. / h as f32);
    let image = if scale < 1. {
        image::imageops::thumbnail(
            &image,
            (w as f32 * scale).round().max(1.) as u32,
            (h as f32 * scale).round().max(1.) as u32,
        )
    } else {
        image
    };
    Some(Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}

fn worker(shared: Shared) {
    let (lock, signal) = &*shared;
    loop {
        let source = {
            let mut jobs = lock.lock().unwrap();
            while jobs.pending.is_empty() && !jobs.closed {
                jobs = signal.wait(jobs).unwrap();
            }
            if jobs.closed {
                return;
            }
            let source = jobs.pending.pop_front().unwrap();
            jobs.busy.insert(source.id());
            source
        };
        let result = decode(&source);
        let mut jobs = lock.lock().unwrap();
        if jobs.closed {
            return;
        }
        jobs.busy.remove(&source.id());
        jobs.done.push((source.id(), result));
        drop(jobs);
        super::super::glass::wake();
    }
}

#[derive(Default)]
struct Cache {
    shared: Shared,
    started: Option<bool>,
    entries: VecDeque<Reply>,
    pinned: HashSet<Id>,
    visible: HashSet<Id>,
    wanted: Vec<Handle>,
}
impl Drop for Cache {
    fn drop(&mut self) {
        let (lock, signal) = &*self.shared;
        lock.lock().unwrap().closed = true;
        signal.notify_all();
    }
}
impl Cache {
    fn begin(&mut self, top: bool) {
        self.visible.clear();
        if top {
            self.pinned.clear();
        }
        self.entries
            .extend(self.shared.0.lock().unwrap().done.drain(..));
    }
    fn lookup(&mut self, source: &Handle, top: bool) -> Option<Handle> {
        if self.started == Some(false) {
            return Some(source.clone());
        }
        let key = source.id();
        if top && self.pinned.len() < TOP {
            self.pinned.insert(key);
        }
        let first = self.visible.insert(key);
        if let Some(i) = self.entries.iter().position(|(id, _)| *id == key) {
            let entry = self.entries.remove(i)?;
            let handle = entry.1.clone();
            self.entries.push_back(entry);
            return handle;
        }
        if first {
            self.wanted.push(source.clone());
        }
        None
    }
    fn finish(&mut self) {
        // Do not retry a broken file on every redraw. After leaving the viewport
        // a restored file at the same path should be eligible for another read.
        self.entries
            .retain(|(id, image)| image.is_some() || self.visible.contains(id));
        // Never evict an on-screen entry, even on a very large display.
        while self.entries.len() > RECENT + TOP {
            let Some(i) = self
                .entries
                .iter()
                .position(|(id, _)| !self.pinned.contains(id) && !self.visible.contains(id))
            else {
                break;
            };
            self.entries.remove(i);
        }
        if self.started.is_none() && !self.wanted.is_empty() {
            let mut running = false;
            for _ in 0..2 {
                let shared = self.shared.clone();
                running |= std::thread::Builder::new()
                    .name("catalog-cover".into())
                    .spawn(move || worker(shared))
                    .is_ok();
            }
            self.started = Some(running);
            if !running {
                self.wanted.clear();
                super::super::glass::wake();
                return;
            }
        }
        let (lock, signal) = &*self.shared;
        let mut jobs = lock.lock().unwrap();
        jobs.replace(std::mem::take(&mut self.wanted));
        if !jobs.pending.is_empty() {
            signal.notify_all();
        }
    }
}

type Frame = (Rc<RefCell<Cache>>, bool);
thread_local! {
    static ACTIVE:RefCell<Option<Frame>>=const{RefCell::new(None)};
}
#[derive(Default)]
pub(crate) struct Posters(OnceCell<Rc<RefCell<Cache>>>);
impl Posters {
    pub(crate) fn frame(&self, top: bool, draw: impl FnOnce()) {
        let cache = self.0.get_or_init(Default::default);
        cache.borrow_mut().begin(top);
        let old = ACTIVE.replace(Some((cache.clone(), top)));
        draw();
        ACTIVE.set(old);
        cache.borrow_mut().finish();
    }
}
// Non-catalog images and the five shared built-in backgrounds stay native.
pub(super) fn resolve(source: &Handle) -> Option<Handle> {
    if matches!(source, Handle::Path(..)) {
        ACTIVE.with_borrow(|active| match active {
            Some((cache, top)) => cache.borrow_mut().lookup(source, *top),
            None => Some(source.clone()),
        })
    } else {
        Some(source.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jumping_replaces_pending_and_skips_inflight_and_ready() {
        let mut jobs = Jobs::default();
        let cards: Vec<_> = (0..2200)
            .map(|i| Handle::from_path(i.to_string()))
            .collect();
        jobs.busy.insert(cards[0].id());
        jobs.done.push((cards[1].id(), None));
        for chunk in cards[..300].chunks(12) {
            jobs.replace(chunk.to_vec());
            assert!(jobs.pending.len() <= 12);
        }
        jobs.replace(cards[..12].to_vec());
        assert!(
            jobs.pending
                .iter()
                .map(Handle::id)
                .eq(cards[2..12].iter().map(Handle::id))
        );
    }
    #[test]
    fn missing_cover_retries_only_after_leaving_the_viewport() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("restored.png");
        let source = Handle::from_path(&path);
        let mut cache = Cache::default();
        cache
            .shared
            .0
            .lock()
            .unwrap()
            .done
            .push((source.id(), decode(&source)));
        for _ in 0..3 {
            cache.begin(true);
            assert!(cache.lookup(&source, true).is_none());
            assert!(cache.wanted.is_empty());
            cache.finish();
        }
        cache.begin(false);
        cache.finish();
        image::RgbaImage::new(880, 1280).save(&path).unwrap();
        cache.begin(true);
        assert!(cache.lookup(&source, true).is_none());
        assert_eq!(cache.wanted.len(), 1);
        let restored = decode(&cache.wanted[0]);
        assert!(matches!(
            restored,
            Some(Handle::Rgba {
                width: 440,
                height: 640,
                ..
            })
        ));
    }
    #[test]
    fn top_covers_survive_scrolling_past_hundreds_of_images() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.png");
        image::RgbaImage::new(8, 12).save(&original).unwrap();
        let cards: Vec<_> = (0..300)
            .map(|i| {
                let path = dir.path().join(format!("{i}.png"));
                std::fs::hard_link(&original, &path).unwrap();
                Handle::from_path(path)
            })
            .collect();
        let posters = Posters::default();
        let page = |i| {
            let mut ids = Vec::new();
            posters.frame(i == 0, || {
                for h in &cards[i..i + 12] {
                    if let Some(entry) = resolve(h) {
                        ids.push(entry.id());
                    }
                }
            });
            ids
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut first = Vec::new();
        for i in (0..300).step_by(12) {
            loop {
                let ids = page(i);
                if ids.len() == 12 {
                    if i == 0 {
                        first = ids;
                    }
                    break;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        assert_eq!(page(0), first);
        assert!(posters.0.get().unwrap().borrow().entries.len() <= TOP + RECENT);
    }
}
