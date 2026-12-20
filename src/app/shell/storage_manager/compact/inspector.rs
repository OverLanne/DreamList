//! File selection and bounded background decoding for the exceptions sheet.
use super::*;
pub(super) const ROW: f32 = 64.;
const VISIBLE: usize = 6;
#[derive(Debug, Clone)]
pub enum Update {
    Scroll(usize),
    Split(u8),
    Preview(Uuid, usize, Result<Arc<Sample>, String>),
    Thumbs(Uuid, Vec<(usize, Option<Handle>)>),
}
pub(super) fn event(u: Update) -> Message {
    msg(Event::Inspect(u))
}
pub(super) struct Inspector {
    pub inv: Arc<Inventory>,
    pub plan: Arc<Plan>,
    pub ids: Vec<usize>,
    pub first: usize,
    pub current: Option<usize>,
    pub sample: Option<Result<Arc<Sample>, String>>,
    pub cut: u8,
    pub started: Instant,
    pub thumbs: HashMap<usize, Option<Handle>>,
    initially_kept: HashSet<usize>,
    token: Uuid,
    cancel: Arc<AtomicBool>,
    pending: Option<usize>,
    fetching: bool,
}
impl Drop for Inspector {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
pub(super) fn size_reason(original: u64, encoded: u64) -> &'static str {
    if original == encoded {
        "Размер файла не изменился"
    } else {
        "Оригинал меньше сжатой версии"
    }
}
impl Inspector {
    pub fn open(
        inv: Arc<Inventory>,
        plan: Arc<Plan>,
        keep: &HashSet<usize>,
        last: Option<usize>,
    ) -> (Self, Task<Message>) {
        let n = inv.assets.len();
        let mut ids: Vec<_> = (0..n + inv.exclusions.len()).collect();
        // Keep the order stable while checkboxes change. Previously selected files
        // and automatic exceptions are reachable without scrolling the whole library.
        ids.sort_by_key(|&id| {
            if keep.contains(&id) {
                0
            } else if Some(id) == last {
                1
            } else if id >= n {
                2
            } else if !plan.has(id) && plan.profiles[inv.assets[id].group] != 0 {
                3
            } else {
                4
            }
        });
        let mut panel = Self {
            inv,
            plan,
            ids,
            first: 0,
            current: None,
            sample: None,
            cut: 53,
            started: Instant::now(),
            thumbs: HashMap::new(),
            initially_kept: keep.clone(),
            token: Uuid::new_v4(),
            cancel: Arc::default(),
            pending: None,
            fetching: false,
        };
        let task = if let Some(&id) = panel.ids.first() {
            Task::batch([panel.select(id), panel.load_thumbs()])
        } else {
            Task::none()
        };
        (panel, task)
    }
    pub fn editable(&self) -> Option<usize> {
        self.current.filter(|&id| {
            self.plan.has(id)
                || self.inv.originals.contains(&id)
                || self.initially_kept.contains(&id)
        })
    }
    pub fn reason(&self, id: usize) -> Option<&'static str> {
        if self.plan.has(id)
            || self.inv.originals.contains(&id)
            || self.initially_kept.contains(&id)
        {
            return None;
        }
        if let Some(index) = id.checked_sub(self.inv.assets.len()) {
            return self.inv.exclusions.get(index).map(|item| item.1);
        }
        if let Some(bytes) = self.plan.rejected_size(id) {
            return Some(size_reason(self.inv.assets[id].bytes, bytes));
        }
        Some(if self.plan.profiles[self.inv.assets[id].group] == 0 {
            "Выберите сжатие на шаге «Профиль»"
        } else {
            "Нет подходящей замены для этого профиля"
        })
    }
    pub fn targets(&self) -> Vec<Focus> {
        let mut t = vec![focus(Click::Details)];
        t.extend(
            self.ids
                .iter()
                .skip(self.first)
                .take(VISIBLE)
                .map(|&i| focus(Click::Inspect(i))),
        );
        if let Some(i) = self.editable() {
            t.push(focus(Click::Keep(i)))
        }
        t
    }
    pub fn select(&mut self, id: usize) -> Task<Message> {
        if self.inv.asset(id).is_none() || self.current == Some(id) {
            return Task::none();
        }
        self.current = Some(id);
        self.cut = 53;
        self.sample = None;
        self.started = Instant::now();
        self.load_sample()
    }
    fn load_sample(&mut self) -> Task<Message> {
        let Some(id) = self.current else {
            return Task::none();
        };
        if self.pending.is_some() {
            return Task::none();
        }
        self.pending = Some(id);
        let cancel = self.cancel.clone();
        let (inv, plan, token) = (self.inv.clone(), self.plan.clone(), self.token);
        worker::run(
            move || {
                Self::sample(&inv, &plan, id, &cancel)
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            },
            move |r| event(Update::Preview(token, id, r)),
        )
    }
    pub fn sample(
        inv: &Inventory,
        plan: &Plan,
        id: usize,
        cancel: &AtomicBool,
    ) -> store_result::Result<Sample> {
        store::check(cancel)?;
        let bytes = inv.read(id)?;
        store::check(cancel)?;
        let before = picture(&bytes)?;
        store::check(cancel)?;
        let after = if plan.has(id) {
            Some(picture(&plan.prepared(id)?)?)
        } else {
            None
        };
        Ok(Sample {
            before,
            after,
            rejected_bytes: plan.rejected_size(id),
        })
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.first.saturating_sub(2)..(self.first + VISIBLE + 3).min(self.ids.len())
    }
    fn load_thumbs(&mut self) -> Task<Message> {
        if self.fetching {
            return Task::none();
        }
        let visible = &self.ids[self.range()];
        if self.thumbs.len() > 32 {
            self.thumbs.retain(|key, _| visible.contains(key))
        }
        let batch: Vec<_> = visible
            .iter()
            .copied()
            .filter(|id| !self.thumbs.contains_key(id))
            .take(3)
            .collect();
        if batch.is_empty() {
            return Task::none();
        }
        self.fetching = true;
        let (inv, cancel, token) = (self.inv.clone(), self.cancel.clone(), self.token);
        worker::run(
            move || {
                let mut entries = Vec::new();
                for id in batch {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let handle = inv
                        .read(id)
                        .and_then(|bytes| scaled_picture(&bytes, 112))
                        .ok()
                        .map(|p| p.handle);
                    entries.push((id, handle))
                }
                Ok(entries)
            },
            move |result| event(Update::Thumbs(token, result.unwrap_or_default())),
        )
    }
    pub fn update(&mut self, e: Update) -> Task<Message> {
        match e {
            Update::Scroll(first) => {
                self.first = first.min(self.ids.len().saturating_sub(1));
                return self.load_thumbs();
            }
            Update::Split(value) => self.cut = value.min(100),
            Update::Preview(token, id, result)
                if token == self.token && self.pending == Some(id) =>
            {
                self.pending = None;
                if self.current != Some(id) {
                    return self.load_sample();
                }
                self.sample = Some(result);
            }
            Update::Thumbs(token, entries) if token == self.token => {
                self.fetching = false;
                if !entries.is_empty() {
                    self.thumbs.extend(entries);
                    return self.load_thumbs();
                }
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::model::{DraftCard, Media, MediaKind},
        storage::{
            library::Library,
            media_quality::{Decision, Mode, STORE},
            transaction::hash,
        },
    };
    use image::{
        ImageEncoder,
        codecs::png::{CompressionType, FilterType, PngEncoder},
    };

    fn fixture(path: &std::path::Path) -> (Library, Arc<Inventory>, Arc<Plan>) {
        let mut lib = Library::create_for_ui(path).unwrap();
        let mut card = DraftCard::new("2026-01-01T12:00:00+03:00".parse().unwrap());
        let mut files = HashMap::new();
        let mut decisions = HashMap::new();
        for i in 0..4 {
            let id = MediaId::new();
            let mut bytes = vec![];
            PngEncoder::new_with_quality(
                &mut bytes,
                CompressionType::Uncompressed,
                FilterType::NoFilter,
            )
            .write_image(
                &vec![20 + i; 128 * 128 * 3],
                128,
                128,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
            card.media.push(Media {
                id,
                path: format!("media/{id}.png"),
                original_name: format!("Фото {i}"),
                kind: MediaKind::Photo,
                width: 128,
                height: 128,
                duration_ms: None,
            });
            if i >= 2 {
                decisions.insert(
                    id,
                    Decision {
                        hash: hash(&bytes),
                        mode: if i == 2 {
                            Mode::Original
                        } else {
                            Mode::Ineligible
                        },
                    },
                );
            }
            files.insert(id, bytes);
        }
        lib.save_new(&card, &[], &files).unwrap();
        std::fs::write(
            lib.root().join(STORE),
            serde_json::to_vec(&HashMap::from([(card.id, decisions)])).unwrap(),
        )
        .unwrap();
        let cancel = AtomicBool::new(false);
        let inv = Arc::new(Inventory::scan(lib.root(), &cancel).unwrap());
        let plan = Arc::new(Plan::prepare(&inv, [2, 0], &cancel).unwrap());
        assert_eq!(inv.protected, [1, 1]);
        assert!(plan.has(0) && plan.has(1));
        (lib, inv, plan)
    }

    #[test]
    fn profile_can_clear_manual_protection_without_a_compressed_preview() {
        let temp = tempfile::tempdir().unwrap();
        let (lib, _, _) = fixture(&temp.path().join("source"));
        let cancel = AtomicBool::new(false);
        let inv = Arc::new(Inventory::scan(lib.root(), &cancel).unwrap().for_wizard());
        let id = *inv.originals.iter().next().unwrap();
        let plan = Plan::prepare(&inv, [0, 0], &cancel).unwrap();
        let sample = Inspector::sample(&inv, &plan, id, &cancel).unwrap();
        assert!(sample.after.is_none());
        let mut shell = Shell::with_demo(true);
        shell.storage.wizard = Some(Wizard {
            inv: Some(inv.clone()),
            sample: Some(Arc::new(sample)),
            keep: inv.originals.clone(),
            indices: [id, 0],
            ..Wizard::default()
        });
        let w = shell.storage.wizard.as_ref().unwrap();
        assert!(w.targets().contains(&focus(Click::Keep(id))));
        let _ = shell.update_wizard(Event::Click(Click::Keep(id)));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert!(!w.keep.contains(&id));
        let dest = store::destination(lib.root(), temp.path(), "copy").unwrap();
        store::publish(&inv, &plan, &w.keep, &dest, 0, &cancel).unwrap();
        assert_eq!(
            Inventory::scan(lib.root(), &cancel).unwrap().protected,
            [1, 1]
        );
        assert_eq!(Inventory::scan(&dest, &cancel).unwrap().protected, [0, 1]);
        assert_eq!(
            std::fs::read(dest.join(&inv.assets[id].path)).unwrap(),
            inv.read(id).unwrap()
        );
    }

    #[test]
    fn manual_protection_can_be_removed_for_one_copy_only() {
        let temp = tempfile::tempdir().unwrap();
        let (lib, _, _) = fixture(&temp.path().join("source"));
        let cancel = AtomicBool::new(false);
        let inv = Arc::new(Inventory::scan(lib.root(), &cancel).unwrap().for_wizard());
        let id = *inv.originals.iter().next().unwrap();
        let retry = inv.assets.iter().position(|a| a.label == "Фото 3").unwrap();
        assert_eq!(inv.protected, [0, 0]);
        assert!(!inv.originals.contains(&retry));
        let plan = Arc::new(Plan::prepare(&inv, [2, 0], &cancel).unwrap());
        let mut shell = Shell::with_demo(true);
        shell.storage.wizard = Some(Wizard {
            inv: Some(inv.clone()),
            plan: Some(plan.clone()),
            keep: inv.originals.clone(),
            step: 1,
            profiles: plan.profiles,
            ..Wizard::default()
        });
        let _ = shell.update_wizard(Event::Click(Click::Details));
        assert!(plan.has(retry));
        let _ = shell.update_wizard(Event::Click(Click::Inspect(retry)));
        let _ = shell.update_wizard(Event::Click(Click::Keep(retry)));
        assert!(shell.storage.wizard.as_ref().unwrap().keep.contains(&retry));
        let protected = store::destination(lib.root(), temp.path(), "protected").unwrap();
        store::publish(
            &inv,
            &plan,
            &shell.storage.wizard.as_ref().unwrap().keep,
            &protected,
            0,
            &cancel,
        )
        .unwrap();
        let copy = Inventory::scan(&protected, &cancel).unwrap();
        assert_eq!(copy.protected, [2, 0]);
        assert_eq!(
            std::fs::read(protected.join(&inv.assets[retry].path)).unwrap(),
            inv.read(retry).unwrap()
        );
        let _ = shell.update_wizard(Event::Click(Click::Keep(retry)));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert_eq!(w.keep, inv.originals);
        let before = w.sizes(&inv);
        let _ = shell.update_wizard(Event::Click(Click::Inspect(id)));
        let _ = shell.update_wizard(Event::Click(Click::Keep(id)));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert!(!w.keep.contains(&id));
        assert!(w.sizes(&inv)[0] < before[0]);
        let dest = store::destination(lib.root(), temp.path(), "copy").unwrap();
        store::publish(&inv, &plan, &w.keep, &dest, 0, &cancel).unwrap();
        assert_eq!(
            Inventory::scan(lib.root(), &cancel).unwrap().protected,
            [1, 1]
        );
        let copy = Inventory::scan(&dest, &cancel).unwrap();
        assert_eq!(copy.protected, [0, 0]);
        let output = copy
            .assets
            .iter()
            .position(|a| a.label == "Фото 3")
            .unwrap();
        assert_eq!(copy.read(output).unwrap(), plan.prepared(retry).unwrap());
        assert!(copy.assets[output].bytes < inv.assets[retry].bytes);
        let _ = shell.update_wizard(Event::Click(Click::Keep(id)));
        assert_eq!(shell.storage.wizard.as_ref().unwrap().keep, inv.originals);
    }

    #[test]
    fn stale_preview_and_thumbnails_cannot_replace_the_current_selection() {
        let temp = tempfile::tempdir().unwrap();
        let (_lib, inv, plan) = fixture(temp.path());
        let (mut panel, _) =
            Inspector::open(inv.clone(), plan.clone(), &HashSet::from([1]), Some(0));
        assert_eq!(panel.current, Some(1));
        let token = panel.token;
        let _ = panel.update(Update::Split(77));
        let _ = panel.select(0);
        assert_eq!(panel.cut, 53);
        let _ = panel.update(Update::Preview(token, 1, Err("Опоздавший ответ".into())));
        assert!(panel.sample.is_none());
        assert_eq!(panel.pending, Some(0));
        let foreign = Uuid::new_v4();
        let _ = panel.update(Update::Thumbs(foreign, vec![(0, None)]));
        let _ = panel.update(Update::Preview(foreign, 0, Err("Закрытое окно".into())));
        assert!(panel.thumbs.is_empty() && panel.sample.is_none());
        let sample = Inspector::sample(&inv, &plan, 0, &panel.cancel).unwrap();
        assert_eq!(
            sample.after.as_ref().unwrap().bytes,
            plan.prepared(0).unwrap().len() as u64
        );
        let _ = panel.update(Update::Preview(token, 0, Ok(Arc::new(sample))));
        assert!(panel.sample.as_ref().unwrap().is_ok());
        let _ = panel.select(usize::MAX);
        assert_eq!(panel.current, Some(0));
        let _ = panel.update(Update::Scroll(usize::MAX));
        assert!(panel.range().end <= panel.ids.len());
        let cancel = panel.cancel.clone();
        drop(panel);
        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn changing_profile_preserves_manual_choice_and_allows_undo() {
        let temp = tempfile::tempdir().unwrap();
        let (_lib, inv, plan) = fixture(&temp.path().join("source"));
        let mut shell = Shell::with_demo(true);
        shell.storage.wizard = Some(Wizard {
            inv: Some(inv.clone()),
            profiles: plan.profiles,
            keep: HashSet::from([0]),
            ..Wizard::default()
        });
        let _ = shell.update_wizard(Event::Choice(1, 0));
        assert!(shell.storage.wizard.as_ref().unwrap().keep.contains(&0));
        let plan = Plan::prepare(&inv, [0, 0], &AtomicBool::new(false)).unwrap();
        assert!(!plan.has(0));
        let _ = shell.update_wizard(Event::Prepared(Ok(Arc::new(plan))));
        let _ = shell.update_wizard(Event::Click(Click::Details));
        assert!(shell.storage.wizard.as_ref().unwrap().keep.contains(&0));
        for expected in [false, true] {
            let _ = shell.update_wizard(Event::Click(Click::Keep(0)));
            assert_eq!(
                shell.storage.wizard.as_ref().unwrap().keep.contains(&0),
                expected
            );
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn only_selected_editable_original_affects_estimate_and_published_copy() {
        let temp = tempfile::tempdir().unwrap();
        let (lib, inv, plan) = fixture(&temp.path().join("source"));
        let mut shell = Shell::with_demo(true);
        shell.storage.wizard = Some(Wizard {
            inv: Some(inv.clone()),
            plan: Some(plan.clone()),
            step: 1,
            profiles: plan.profiles,
            ..Wizard::default()
        });
        let _ = shell.update_wizard(Event::Click(Click::Details));
        for id in [2, 3] {
            let _ = shell.update_wizard(Event::Click(Click::Inspect(id)));
            let p = shell
                .storage
                .wizard
                .as_ref()
                .unwrap()
                .details
                .as_ref()
                .unwrap();
            assert!(p.reason(id).is_some() && p.editable().is_none());
            let _ = shell.update_wizard(Event::Click(Click::Keep(id)));
            let _ = shell.update_wizard(Event::Click(Click::Keep(1)));
            assert!(shell.storage.wizard.as_ref().unwrap().keep.is_empty());
        }
        let _ = shell.update_wizard(Event::Click(Click::Inspect(0)));
        let _ = shell.update_wizard(Event::Click(Click::Keep(0)));
        let _ = shell.update_wizard(Event::Click(Click::Details));
        let w = shell.storage.wizard.as_ref().unwrap();
        assert!(w.details.is_none());
        assert_eq!(w.keep, HashSet::from([0]));
        assert_eq!(
            w.sizes(&inv)[0],
            plan.sizes(&inv, &HashSet::new())[0] + plan.extra(&inv, 0)
        );
        let dest = store::destination(lib.root(), temp.path(), "copy").unwrap();
        store::publish(&inv, &plan, &w.keep, &dest, 0, &AtomicBool::new(false)).unwrap();
        for id in [0, 2, 3] {
            let path = dest.join(&inv.asset(id).unwrap().path);
            assert_eq!(std::fs::read(path).unwrap(), inv.read(id).unwrap());
        }
        let changed = dest
            .join(&inv.asset(1).unwrap().path)
            .with_extension("webp");
        assert_eq!(std::fs::read(changed).unwrap(), plan.prepared(1).unwrap());
        for id in 0..4 {
            inv.read(id).unwrap();
        }
    }
}
