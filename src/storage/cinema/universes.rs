//! Presentation metadata, independent of the canonical season/episode owner.
use super::{Links, Title};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use uuid::Uuid;

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Universes {
    /// Additional chronological appearances keyed by the destination chronology.
    pub extra: BTreeMap<Uuid, BTreeSet<Uuid>>,
    pub views: BTreeMap<Uuid, Presentation>,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Presentation {
    pub name: String,
    /// Chapters configured together. A later crossover may add more chapters.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub scope: BTreeSet<Uuid>,
    pub branches: Vec<Branch>,
    pub order: Vec<Uuid>,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Branch {
    pub name: String,
    pub color: usize,
    /// Stable work IDs, including titles shared between several branches.
    pub works: BTreeSet<Uuid>,
    pub titles: BTreeSet<Uuid>,
}

impl Universes {
    pub(super) fn prune(&mut self, old: &Links, links: &Links, titles: &BTreeMap<Uuid, Title>) {
        if self.extra.is_empty() && self.views.is_empty() {
            return;
        }
        let owners: BTreeMap<_, _> = links.chronologies.iter().map(|c| (c.id, c)).collect();
        let works: HashSet<_> = owners
            .values()
            .flat_map(|c| c.works.iter().map(|w| w.id))
            .collect();
        // Joining a standalone title as a season retires its former work ID.
        // Keep that title in its original branches without assigning the
        // entire receiving series to those branches.
        let retired: BTreeMap<_, _> = old
            .chronologies
            .iter()
            .flat_map(|c| &c.works)
            .filter(|w| !works.contains(&w.id))
            .map(|w| (w.id, &w.titles))
            .collect();
        // A chronology can disappear because its last work was merged into
        // another one. Move its secondary appearances only if the surviving
        // titles all have the same unambiguous destination.
        let mut successors = BTreeMap::new();
        for c in &old.chronologies {
            if owners.contains_key(&c.id) {
                continue;
            }
            let mut live = c.order.iter().filter(|&id| titles.contains_key(id));
            if let Some(first) = live.next()
                && let Some((target, _)) = links.find(*first)
                && live.all(|id| target.order.contains(id))
            {
                successors.insert(c.id, target.id);
                if let Some(ids) = self.extra.remove(&c.id) {
                    self.extra.entry(target.id).or_default().extend(ids);
                }
            }
        }
        self.extra.retain(|key, ids| {
            let Some(c) = owners.get(key) else {
                return false;
            };
            ids.retain(|id| titles.contains_key(id) && !c.order.contains(id));
            !ids.is_empty()
        });
        let mut detached = Vec::new();
        for (key, v) in &mut self.views {
            v.scope.retain(|id| owners.contains_key(id));
            let mut seen = HashSet::new();
            v.order
                .retain(|id| titles.contains_key(id) && seen.insert(*id));
            v.branches.retain_mut(|b| {
                b.works.retain(|id| {
                    if let Some(parts) = retired.get(id) {
                        b.titles.extend(parts.iter().copied());
                    }
                    works.contains(id)
                });
                b.titles.retain(|id| titles.contains_key(id));
                !b.works.is_empty() || !b.titles.is_empty()
            });
            if !owners.contains_key(key) {
                detached.push(*key);
            }
        }
        // The key is just one of the chapters, not the owner of every setting.
        // A work can also move to another chronology, taking its IDs with it.
        for key in detached {
            let Some(mut view) = self.views.remove(&key) else {
                continue;
            };
            let mut candidates = view.scope.clone();
            if candidates.is_empty()
                && let Some(&target) = successors.get(&key)
            {
                candidates.insert(target);
            }
            if candidates.is_empty() {
                let ordered: HashSet<_> = view.order.iter().copied().collect();
                for (&id, chapter) in &owners {
                    if chapter.order.iter().any(|i| ordered.contains(i))
                        || view.branches.iter().any(|b| {
                            chapter.works.iter().any(|w| b.works.contains(&w.id))
                                || chapter.order.iter().any(|i| b.titles.contains(i))
                        })
                    {
                        candidates.insert(id);
                    }
                }
            }
            let Some(id) = candidates
                .iter()
                .find(|&id| !self.views.contains_key(id))
                .or_else(|| candidates.first())
                .copied()
            else {
                continue;
            };
            if let Some(existing) = self.views.get_mut(&id) {
                // A branch profile saved for the group supersedes the older
                // individual one. Keep an independent manual order if present.
                if !view.branches.is_empty() && view.scope.contains(&id) {
                    existing.branches = view.branches;
                    existing.scope = view.scope;
                    existing.name = view.name;
                } else {
                    if existing.name.is_empty() {
                        existing.name = view.name;
                    }
                    for b in view.branches {
                        if !existing.branches.contains(&b) {
                            existing.branches.push(b);
                        }
                    }
                }
                let mut seen: HashSet<_> = view.order.iter().copied().collect();
                view.order
                    .extend(existing.order.iter().copied().filter(|i| seen.insert(*i)));
                existing.order = view.order;
            } else {
                self.views.insert(id, view);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::cinema::{Chronology, Work};
    use crate::storage::library::Library;

    #[test]
    fn turning_a_work_into_a_season_preserves_its_branch_after_reopening() {
        for standalone in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let lib = Library::create(dir.path()).unwrap();
            let empty = lib.cinema().unwrap();
            let mut data = empty.clone();
            let [first, second, extra] = ["Первый", "Второй", "Спешл"].map(|name| {
                let mut title = Title::new("Сериалы".into());
                title.name = name.into();
                title.film = false;
                let id = title.id;
                data.catalog.ids.push(id);
                data.titles.insert(id, title);
                id
            });
            let links = &mut data.catalog.links;
            links.prepare(first, "Сериал");
            if standalone {
                links.prepare(second, "Продолжение");
            } else {
                assert!(links.add_work(first, "Сериал", second));
            }
            let key = links.find(first).unwrap().0.id;
            let (chapter, work) = links.find(second).unwrap();
            let original = chapter.id;
            data.universes.extra.insert(original, [extra].into());
            let view = data.universes.views.entry(original).or_default();
            view.scope.insert(original);
            view.branches.push(Branch {
                name: "Линия продолжения".into(),
                works: [work.id].into(),
                color: 4,
                ..Default::default()
            });
            let saved = lib.save_cinema(&empty, data, None).unwrap();
            let mut next = saved.clone();
            assert!(next.catalog.links.add_part(first, "Сериал", second));
            lib.save_cinema(&saved, next, None).unwrap();
            let reopened = lib.cinema().unwrap();
            assert_eq!(reopened.universes.extra[&key], BTreeSet::from([extra]));
            assert_eq!(reopened.universes.views.len(), 1);
            assert_eq!(
                reopened.universes.views[&key].branches,
                [Branch {
                    name: "Линия продолжения".into(),
                    titles: [second].into(),
                    color: 4,
                    ..Default::default()
                }]
            );
            let mut trash = reopened.clone();
            trash.catalog.trash.push(second);
            let saved = lib.save_cinema(&reopened, trash, None).unwrap();
            assert_eq!(saved.universes, reopened.universes);
            let purged = lib.purge_cinema_title(second).unwrap();
            assert!(purged.universes.views[&key].branches.is_empty());
            assert_eq!(purged.universes.extra[&key], BTreeSet::from([extra]));
        }
    }

    #[test]
    fn a_profile_with_only_secondary_titles_follows_the_merged_chapter() {
        let mut titles = BTreeMap::new();
        let [first, second, extra] = ["Сериал", "Продолжение", "Спешл"].map(|name| {
            let mut title = Title::new("Сериалы".into());
            title.name = name.into();
            let id = title.id;
            titles.insert(id, title);
            id
        });
        let mut old = Links::default();
        old.prepare(first, "Сериал");
        old.prepare(second, "Продолжение");
        old.prepare(extra, "Спешл");
        let key = old.find(first).unwrap().0.id;
        let original = old.find(second).unwrap().0.id;
        let mut settings = Universes::default();
        settings.extra.insert(original, [extra].into());
        let view = settings.views.entry(original).or_default();
        view.scope.insert(original);
        view.branches.push(Branch {
            name: "Спешлы".into(),
            titles: [extra].into(),
            ..Default::default()
        });
        let mut merged = old.clone();
        assert!(merged.add_work(first, "Сериал", second));
        settings.prune(&old, &merged, &titles);
        assert_eq!(settings.extra[&key], BTreeSet::from([extra]));
        assert_eq!(
            settings.views[&key].branches[0].titles,
            BTreeSet::from([extra])
        );
    }

    #[test]
    fn deleting_one_chapter_rekeys_the_shared_presentation() {
        let [removed, kept, work] = [1, 2, 3].map(Uuid::from_u128);
        let mut links = Links::default();
        links.chronologies.push(Chronology {
            id: kept,
            name: String::new(),
            order: vec![],
            works: vec![Work {
                id: work,
                short: String::new(),
                titles: vec![],
                unresolved: false,
            }],
        });
        let mut settings = Universes::default();
        settings.views.insert(
            removed,
            Presentation {
                name: "Общий граф".into(),
                scope: BTreeSet::from([removed, kept]),
                branches: vec![Branch {
                    name: "Глава".into(),
                    works: BTreeSet::from([work]),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        settings.views.insert(kept, Presentation::default());
        settings.prune(&Links::default(), &links, &BTreeMap::new());
        assert_eq!(settings.views.len(), 1);
        let saved = &settings.views[&kept];
        assert_eq!(saved.scope, BTreeSet::from([kept]));
        assert_eq!(saved.name, "Общий граф");
        assert_eq!(saved.branches[0].name, "Глава");
    }
}
