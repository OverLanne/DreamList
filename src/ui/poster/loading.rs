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

// Universe cards show many small covers at once. Use the native WebP decoder
// for the app's still covers, preserving the orientation-aware fallback.
fn miniature(source: &Handle) -> Option<Handle> {
    let img = match source {
        Handle::Bytes(_, bytes) => image::load_from_memory(bytes).ok()?,
        Handle::Path(_, path) => decode_miniature(path)?,
        Handle::Rgba { .. } => return Some(source.clone()),
    };
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let rgba = if img.width() > 184 || img.height() > 276 {
        img.thumbnail(184, 276)
    } else {
        img
    }
    .into_rgba8();
    Some(Handle::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}

fn decode_miniature(path: &std::path::Path) -> Option<image::DynamicImage> {
    let native = || {
        if !path.extension()?.eq_ignore_ascii_case("webp")
            || path.metadata().ok()?.len() > 16 * 1024 * 1024
        {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let features = webp::BitstreamFeatures::new(&bytes)?;
        if features.width().checked_mul(features.height())? > 16_000_000
            || (bytes.get(12..16) == Some(b"VP8X")
                && bytes.get(20).is_some_and(|flags| flags & 8 != 0))
        {
            return None;
        }
        let decoded = webp::Decoder::new(&bytes).decode()?;
        let (w, h) = (decoded.width(), decoded.height());
        if decoded.is_alpha() {
            Some(image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(
                w,
                h,
                decoded.to_vec(),
            )?))
        } else {
            Some(image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(
                w,
                h,
                decoded.to_vec(),
            )?))
        }
    };
    native().or_else(|| super::decode_image(path).ok())
}

fn worker(shared: Shared, small: bool) {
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
        let result = if small {
            miniature(&source)
        } else {
            decode(&source)
        };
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

// Iced clips on screen axes after rotating. Crop the directory variant before
// rotation, once per cached thumbnail. Keep the full image for graph spheres.
fn crop_for_fan(source: &Handle) -> Handle {
    let Handle::Rgba {
        width: w,
        height: h,
        pixels,
        ..
    } = source
    else {
        return source.clone();
    };
    let width = ((*h as f32 / super::FAN_ASPECT).round() as u32)
        .max(1)
        .min(*w);
    let height = ((*w as f32 * super::FAN_ASPECT).round() as u32)
        .max(1)
        .min(*h);
    let top = ((*h - height) / 2) as usize;
    let offset = ((*w - width) / 2) as usize * 4;
    let mut crop = Vec::with_capacity(width as usize * height as usize * 4);
    for row in pixels
        .chunks_exact(*w as usize * 4)
        .skip(top)
        .take(height as usize)
    {
        crop.extend_from_slice(&row[offset..offset + width as usize * 4]);
    }
    // The GPU clips the unrotated screen rectangle, so bake the smooth
    // corners and a narrow contrasting edge into the cached fan only.
    if width >= 12 {
        let radius = width as f32 * 0.14;
        let edge = (width as f32 / 65.).max(1.);
        let band = (radius + edge).ceil() as u32;
        for y in 0..height {
            let dy = y.min(height - 1 - y) as f32 + 0.5;
            let range = if dy <= edge { width } else { band };
            let row = &mut crop[(y * width * 4) as usize..];
            for x in 0..range {
                let dx = x.min(width - 1 - x) as f32 + 0.5;
                let d = if dx.max(dy) >= radius {
                    dx.min(dy)
                } else {
                    radius - ((radius - dx).powi(2) + (radius - dy).powi(2)).sqrt()
                };
                let alpha = (d + 0.5).clamp(0., 1.);
                let rim = ((edge - d) * 2. / edge).clamp(0., 1.);
                let tone = if d < edge * 0.52 { 23. } else { 230. };
                let decorate = |px: &mut [u8]| {
                    for c in &mut px[..3] {
                        *c = (*c as f32 + (tone - *c as f32) * rim * 0.65) as u8;
                    }
                    px[3] = (px[3] as f32 * alpha) as u8;
                };
                decorate(&mut row[(x * 4) as usize..]);
                if range != width {
                    decorate(&mut row[((width - 1 - x) * 4) as usize..]);
                }
            }
        }
    }
    Handle::from_rgba(width, height, crop)
}

struct Entry {
    id: Id,
    cover: Option<Handle>,
    fan: Option<Handle>,
}

#[derive(Default)]
struct Cache {
    shared: Shared,
    started: Option<bool>,
    small: bool,
    entries: VecDeque<Entry>,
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
        self.entries.extend(
            self.shared
                .0
                .lock()
                .unwrap()
                .done
                .drain(..)
                .map(|(id, cover)| Entry {
                    id,
                    cover,
                    fan: None,
                }),
        );
    }
    fn lookup(&mut self, source: &Handle, top: bool, fan: bool) -> Option<Handle> {
        if self.started == Some(false) {
            return Some(source.clone());
        }
        let key = source.id();
        if top && self.pinned.len() < TOP {
            self.pinned.insert(key);
        }
        let first = self.visible.insert(key);
        if let Some(i) = self.entries.iter().position(|entry| entry.id == key) {
            let mut entry = self.entries.remove(i)?;
            let handle = if fan && let Some(cover) = &entry.cover {
                Some(entry.fan.get_or_insert_with(|| crop_for_fan(cover)).clone())
            } else {
                entry.cover.clone()
            };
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
            .retain(|entry| entry.cover.is_some() || self.visible.contains(&entry.id));
        // Never evict an on-screen entry, even on a very large display.
        let capacity = if self.small { 240 } else { RECENT + TOP };
        while self.entries.len() > capacity {
            let Some(i) = self.entries.iter().position(|entry| {
                !self.pinned.contains(&entry.id) && !self.visible.contains(&entry.id)
            }) else {
                break;
            };
            self.entries.remove(i);
        }
        if self.started.is_none() && !self.wanted.is_empty() {
            let mut running = false;
            let small = self.small;
            for _ in 0..if small { 4 } else { 2 } {
                let shared = self.shared.clone();
                running |= std::thread::Builder::new()
                    .name("catalog-cover".into())
                    .spawn(move || worker(shared, small))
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
    pub(crate) fn miniatures(&self, top: bool, draw: impl FnOnce()) {
        let cache = self.0.get_or_init(Default::default);
        cache.borrow_mut().small = true;
        self.frame(top, draw);
    }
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
    resolve_as(source, false)
}
pub(super) fn resolve_fan(source: &Handle) -> Option<Handle> {
    let image = resolve_as(source, true)?;
    // Single-frame previews do not run the background worker.
    #[cfg(test)]
    if matches!(image, Handle::Path(..) | Handle::Bytes(..)) {
        return miniature(&image).as_ref().map(crop_for_fan);
    }
    Some(image)
}
fn resolve_as(source: &Handle, fan: bool) -> Option<Handle> {
    if matches!(source, Handle::Path(..)) || (fan && matches!(source, Handle::Bytes(..))) {
        ACTIVE.with_borrow(|active| match active {
            Some((cache, top)) => cache.borrow_mut().lookup(source, *top, fan),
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
    fn fan_centers_crops_and_reuses_them_without_modifying_graph_covers() {
        for (w, h, expected) in [
            (10, 4, (3, 4)),
            (6, 6, (4, 6)),
            (3, 10, (3, 4)),
            (1, 1, (1, 1)),
        ] {
            let path = Handle::from_path("fan.webp");
            let mut cache = Cache::default();
            let image =
                image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
            let source = Handle::from_rgba(w, h, image.into_raw());
            cache
                .shared
                .0
                .lock()
                .unwrap()
                .done
                .push((path.id(), Some(source.clone())));
            cache.begin(true);
            let fan = cache.lookup(&path, true, true).unwrap();
            assert_eq!(cache.lookup(&path, true, true).unwrap().id(), fan.id());
            assert_eq!(cache.lookup(&path, false, false).unwrap().id(), source.id());
            let Handle::Rgba {
                width,
                height,
                pixels,
                ..
            } = fan
            else {
                unreachable!()
            };
            assert_eq!((width, height), expected);
            assert_eq!(pixels.len(), (width * height * 4) as usize);
            for (index, p) in pixels.chunks_exact(4).enumerate() {
                let x = (w - width) / 2 + index as u32 % width;
                let y = (h - height) / 2 + index as u32 / width;
                assert_eq!(p, [x as u8, y as u8, 0, 255]);
            }
        }
    }
    #[test]
    fn built_in_fan_cover_has_the_same_rounded_crop_as_files() {
        let source = Handle::from_bytes(
            include_bytes!("../../../assets/cinema/backgrounds/orbit.png").as_slice(),
        );
        let Handle::Rgba { pixels, width, .. } = resolve_fan(&source).unwrap() else {
            panic!("expected masked thumbnail")
        };
        assert_eq!(pixels[3], 0);
        assert!((12..=184).contains(&width));
        assert_eq!(resolve(&source).unwrap().id(), source.id());
    }

    #[test]
    fn corners_and_outline_rotate_with_the_fan_only() {
        let raw = Handle::from_rgba(140, 200, vec![255; 140 * 200 * 4]);
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = crop_for_fan(&raw)
        else {
            unreachable!()
        };
        let at = |x, y| &pixels[((y * width + x) * 4u32) as usize..][..4];
        for x in [0, width - 1] {
            for y in [0, height - 1] {
                assert_eq!(at(x, y)[3], 0);
            }
        }
        assert!(at(0, height / 2)[0] < 255);
        assert_eq!(at(width / 2, height / 2), &[255; 4]);
    }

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
            assert!(cache.lookup(&source, true, false).is_none());
            assert!(cache.wanted.is_empty());
            cache.finish();
        }
        cache.begin(false);
        cache.finish();
        image::RgbaImage::new(880, 1280).save(&path).unwrap();
        cache.begin(true);
        assert!(cache.lookup(&source, true, false).is_none());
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
    fn universe_thumbnail_is_bounded_and_cached_between_directory_and_graph() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cover.webp");
        image::RgbImage::new(800, 1200).save(&path).unwrap();
        let original = Handle::from_path(path);
        let posters = Posters::default();
        let draw = |top| {
            let mut handle = None;
            posters.miniatures(top, || handle = resolve(&original));
            handle
        };
        assert!(draw(true).is_none());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let loaded = loop {
            if let Some(ready) = draw(true) {
                break ready;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        assert!(matches!(
            loaded,
            Handle::Rgba {
                width: 184,
                height: 276,
                ..
            }
        ));
        assert_eq!(draw(false).unwrap().id(), loaded.id());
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
