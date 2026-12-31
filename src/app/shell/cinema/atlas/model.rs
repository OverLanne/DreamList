use super::*;
use std::collections::{BTreeSet, HashSet};

pub(in crate::app::shell::cinema) struct Chapter {
    pub id: Uuid,
    pub name: String,
    pub ids: Vec<Uuid>,
    pub works: Vec<(Uuid, String, Vec<Uuid>)>,
}
pub(in crate::app::shell::cinema) struct Universe {
    pub key: Uuid,
    pub name: String,
    pub chapters: Vec<Chapter>,
    pub ids: Vec<Uuid>,
    pub legend_widths: OnceCell<Vec<f32>>,
    pub directory_title: std::cell::RefCell<Option<(u32, String)>>,
    pub directory_covers: OnceCell<Vec<Uuid>>,
    pub memberships: HashMap<Uuid, Vec<usize>>,
    pub watched: usize,
    pub branches: Vec<Branch>,
    pub unavailable: Vec<Branch>,
    pub crossings: Vec<[Uuid; 2]>,
}
impl Universe {
    pub fn members(&self, b: &Branch) -> HashSet<Uuid> {
        let mut set: HashSet<_> = b.titles.iter().copied().collect();
        for (id, _, parts) in self.chapters.iter().flat_map(|c| &c.works) {
            if b.works.contains(id) {
                set.extend(parts)
            }
        }
        set
    }
    pub fn ordered(&self, data: &Cinema, order: Order) -> Vec<Uuid> {
        let mut ids = self.ids.clone();
        match order {
            Order::Story => {}
            Order::Release => {
                ids.sort_by_cached_key(|i| data.titles[i].premiere_date().unwrap_or(NaiveDate::MAX))
            }
            Order::Manual => {
                let mut index = HashMap::new();
                // A joint ordering wins. Append unseen titles in the order
                // previously saved in their own chapter.
                for key in std::iter::once(self.key).chain(
                    self.chapters
                        .iter()
                        .map(|c| c.id)
                        .filter(|k| *k != self.key),
                ) {
                    if let Some(saved) = data.universes.views.get(&key) {
                        for &i in &saved.order {
                            let n = index.len();
                            index.entry(i).or_insert(n);
                        }
                    }
                }
                ids.sort_by_key(|i| index.get(i).copied().unwrap_or(usize::MAX));
            }
        }
        ids
    }
}

pub(super) fn index(data: &Cinema) -> Vec<Universe> {
    let links = data.links();
    let trash: HashSet<_> = data.catalog.trash.iter().copied().collect();
    let live = |id: &Uuid| !trash.contains(id) && data.titles.contains_key(id);
    let mut chapters = BTreeMap::new();
    let mut owners = HashMap::new();
    let mut adj = HashMap::<Uuid, BTreeSet<Uuid>>::new();
    let mut connect = |a, b| {
        if a != b {
            adj.entry(a).or_default().insert(b);
            adj.entry(b).or_default().insert(a);
        }
    };
    for c in &links.chronologies {
        let mut ids: Vec<_> = c.order.iter().copied().filter(&live).collect();
        // Secondary appearances are references only. Never insert them in Links::order.
        for &i in data
            .universes
            .extra
            .get(&c.id)
            .into_iter()
            .flatten()
            .filter(|i| live(i))
        {
            if !ids.contains(&i) {
                let at = data.titles[&i]
                    .premiere_date()
                    .and_then(|d| {
                        ids.iter()
                            .position(|j| data.titles[j].premiere_date().is_some_and(|p| p > d))
                    })
                    .unwrap_or(ids.len());
                ids.insert(at, i);
            }
        }
        let Some(first) = ids.first() else { continue };
        for i in &ids {
            if let Some(prev) = owners.insert(*i, c.id) {
                connect(c.id, prev)
            }
        }
        let mut works = Vec::new();
        for work in c.ordered_works() {
            let parts: Vec<_> = c.ordered_parts(work).filter(&live).collect();
            if let Some(key) = parts.first() {
                works.push((
                    work.id,
                    work.display_name(&data.titles[key]).to_owned(),
                    parts,
                ))
            }
        }
        let name = if c.name.trim().is_empty() {
            data.titles[first].name_in_links().to_owned()
        } else {
            c.name.clone()
        };
        chapters.insert(
            c.id,
            Chapter {
                id: c.id,
                name,
                ids,
                works,
            },
        );
    }
    for [a, b] in links.crossover_pairs() {
        if chapters.contains_key(&a) && chapters.contains_key(&b) {
            connect(a, b)
        }
    }
    let mut out = vec![];
    while let Some((root, first)) = chapters.pop_first() {
        let mut group = vec![first];
        let mut i = 0;
        while i < group.len() {
            for id in adj.get(&group[i].id).into_iter().flatten() {
                if let Some(c) = chapters.remove(id) {
                    group.push(c)
                }
            }
            i += 1;
        }
        group.sort_by_key(|c| {
            std::cmp::Reverse((adj.get(&c.id).map_or(0, BTreeSet::len), c.ids.len()))
        });
        let mut seen = HashSet::new();
        let mut ids: Vec<_> = group
            .iter()
            .flat_map(|c| c.ids.iter().copied())
            .filter(|i| seen.insert(*i))
            .collect();
        if ids.len() < 2 {
            continue;
        }
        let keys: HashSet<_> = group.iter().map(|c| c.id).collect();
        let mut prefs: Vec<_> = group
            .iter()
            .filter_map(|c| data.universes.views.get(&c.id).map(|p| (c.id, p)))
            .collect();
        prefs.sort_by_key(|(id, p)| {
            (
                std::cmp::Reverse(p.scope.iter().filter(|k| keys.contains(*k)).count()),
                p.branches.is_empty(),
                *id,
            )
        });
        let key = prefs.first().map_or(root, |p| p.0);
        let base = group[0].name.split(" — ").next().unwrap_or_default();
        let name = prefs
            .iter()
            .map(|p| p.1.name.trim())
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if group.len() > 1 && group.iter().all(|c| c.name.starts_with(base)) {
                    base
                } else {
                    &group[0].name
                }
            })
            .to_owned();
        let watched = ids
            .iter()
            .filter(|id| matches!(data.titles[id].status, WATCHED | REWATCHING))
            .count();
        let mut branches = vec![];
        let mut unavailable = vec![];
        let mut configured = HashSet::new();
        let works: HashMap<_, _> = group
            .iter()
            .flat_map(|c| &c.works)
            .map(|(k, _, parts)| (*k, parts))
            .collect();
        // A combined profile supersedes the individual profiles in its scope.
        // If a crossover is removed, do not render branches from the other map.
        for (chapter, p) in prefs {
            if configured.contains(&chapter) {
                continue;
            }
            let before = branches.len();
            for b in &p.branches {
                // Keep invisible assignments in the saved profile, even while
                // the corresponding titles are in the trash.
                if b.works.iter().any(|id| works.contains_key(id))
                    || b.titles.iter().any(|id| seen.contains(id))
                {
                    branches.push(b.clone());
                } else if !unavailable.contains(b) {
                    unavailable.push(b.clone());
                }
            }
            if branches.len() > before {
                configured.insert(chapter);
                configured.extend(p.scope.iter().copied());
            }
        }
        for c in &group {
            if configured.contains(&c.id) {
                continue;
            }
            let owned: HashSet<_> = c.works.iter().flat_map(|w| w.2.iter().copied()).collect();
            let titles: BTreeSet<_> = c
                .ids
                .iter()
                .copied()
                .filter(|i| !owned.contains(i))
                .collect();
            let per_work = group.len() == 1 && c.works.len() > 1;
            if per_work {
                for (k, name, _) in &c.works {
                    branches.push(Branch {
                        name: name.clone(),
                        color: branches.len(),
                        works: BTreeSet::from([*k]),
                        ..Default::default()
                    })
                }
                if titles.is_empty() {
                    continue;
                }
            }
            let short = c
                .name
                .strip_prefix(&name)
                .and_then(|s| s.strip_prefix(" — "))
                .unwrap_or(&c.name);
            branches.push(Branch {
                name: short.to_owned(),
                color: branches.len(),
                works: if per_work {
                    BTreeSet::new()
                } else {
                    c.works.iter().map(|x| x.0).collect()
                },
                titles,
            });
        }
        let mut memberships = HashMap::<Uuid, Vec<usize>>::new();
        for (i, b) in branches.iter().enumerate() {
            for &id in b.titles.iter().chain(
                b.works
                    .iter()
                    .filter_map(|k| works.get(k))
                    .flat_map(|parts| parts.iter()),
            ) {
                if !seen.contains(&id) {
                    continue;
                }
                let list = memberships.entry(id).or_default();
                if list.last() != Some(&i) {
                    list.push(i);
                }
            }
        }
        let ranks = story_ranks(&group, &ids);
        ids.sort_by_key(|i| ranks[i]);
        let crossings = links
            .crossover_pairs()
            .filter(|[a, b]| keys.contains(a) && keys.contains(b))
            .collect();
        out.push(Universe {
            key,
            name,
            ids,
            legend_widths: OnceCell::new(),
            directory_title: Default::default(),
            directory_covers: OnceCell::new(),
            memberships,
            watched,
            chapters: group,
            branches,
            unavailable,
            crossings,
        });
    }
    out.sort_by_cached_key(|u| {
        (
            std::cmp::Reverse((u.chapters.len() > 1, u.ids.len())),
            u.name.to_lowercase(),
        )
    });
    out
}

/// Assign simultaneous titles the same column. An appearance inserted by
/// premiere date is a softer constraint than the actual chronology of a work.
fn story_ranks(group: &[Chapter], ids: &[Uuid]) -> HashMap<Uuid, usize> {
    let index: HashMap<_, _> = ids.iter().enumerate().map(|(n, &id)| (id, n)).collect();
    if group.len() == 1 {
        return index;
    }
    let mut outgoing = vec![Vec::new(); ids.len()];
    let mut incoming = vec![0usize; ids.len()];
    let mut canonical = incoming.clone();
    for c in group {
        let owned: HashSet<_> = c.works.iter().flat_map(|w| w.2.iter().copied()).collect();
        let mut previous = None;
        let mut previous_owner = None;
        for id in &c.ids {
            let j = index[id];
            let mut link = |i: usize, required: bool| {
                outgoing[i].push((j, required));
                incoming[j] += 1;
                if required {
                    canonical[j] += 1;
                }
            };
            let native = owned.contains(id);
            if let Some(i) = previous {
                link(i, native && Some(i) == previous_owner);
            }
            if native {
                // Keep the canonical edge across a secondary appearance, even
                // if the latter creates a cycle in the combined graph.
                if let Some(i) = previous_owner
                    && Some(i) != previous
                {
                    link(i, true);
                }
                previous_owner = Some(j);
            }
            previous = Some(j);
        }
    }
    let roots = |counts: &[usize]| {
        (0..ids.len())
            .filter(|&i| counts[i] == 0)
            .collect::<BTreeSet<_>>()
    };
    let mut ready = roots(&incoming);
    let mut native_ready = roots(&canonical);
    let mut ranks = HashMap::new();
    let mut wave = 0;
    while !native_ready.is_empty() {
        // Every title belongs to at most one canonical chronology. Only
        // secondary edges can form a cycle. Break ties in stable input order.
        if ready.is_empty()
            && let Some(&i) = native_ready.first()
        {
            ready.insert(i);
        }
        for i in std::mem::take(&mut ready) {
            native_ready.remove(&i);
            ranks.insert(ids[i], wave);
            for &(j, required) in &outgoing[i] {
                if ranks.contains_key(&ids[j]) {
                    continue;
                }
                if required {
                    canonical[j] -= 1;
                    if canonical[j] == 0 {
                        native_ready.insert(j);
                    }
                }
                incoming[j] -= 1;
                if incoming[j] == 0 {
                    ready.insert(j);
                }
            }
        }
        wave += 1;
    }
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chapter(id: u128, order: &[u128], native: &[u128]) -> Chapter {
        let ids = |values: &[u128]| values.iter().copied().map(Uuid::from_u128).collect();
        Chapter {
            id: Uuid::from_u128(id),
            name: String::new(),
            ids: ids(order),
            works: vec![(Uuid::from_u128(id), String::new(), ids(native))],
        }
    }

    #[test]
    fn shared_title_waits_for_both_paths() {
        let ids = [1, 2, 3, 4, 5].map(Uuid::from_u128);
        let chapters = [
            chapter(10, &[1, 2, 3], &[1, 2, 3]),
            chapter(11, &[4, 1, 5], &[4, 5]),
        ];
        let ranks = story_ranks(&chapters, &ids);
        assert_eq!(ids.map(|id| ranks[&id]), [1, 2, 3, 0, 2]);
    }

    #[test]
    fn conflicting_appearances_preserve_canonical_order() {
        let ids = [3, 2, 1, 4].map(Uuid::from_u128);
        let chapters = [
            chapter(10, &[3, 2, 1], &[3]),
            chapter(11, &[1, 4, 2], &[1, 2]),
        ];
        let ranks = story_ranks(&chapters, &ids);
        assert_eq!(ids.map(|id| ranks[&id]), [0, 3, 1, 2]);
    }

    #[test]
    fn joining_and_splitting_chapters_keeps_branch_profiles_separate() {
        let mut data = State::demo().data;
        let [a, b] = [101, 102].map(Uuid::from_u128);
        data.join(a, b);
        let separate = index(&data);
        assert_eq!(separate.len(), 2);
        let (left, right) = (separate[0].key, separate[1].key);
        for u in &separate {
            let p = data.universes.views.entry(u.key).or_default();
            p.scope.insert(u.key);
            p.order = u.ids.iter().rev().copied().collect();
            p.branches = vec![Branch {
                name: u.name.clone(),
                titles: u.ids.iter().copied().collect(),
                ..Default::default()
            }];
        }
        data.catalog.links.set_crossover(left, right, true);
        let joined = index(&data);
        assert_eq!(joined.len(), 1);
        let u = &joined[0];
        assert_eq!(u.branches.len(), 2);
        let manual = u.ordered(&data, Order::Manual);
        for part in &separate {
            let ids: Vec<_> = manual
                .iter()
                .copied()
                .filter(|i| part.ids.contains(i))
                .collect();
            assert_eq!(ids, data.universes.views[&part.key].order);
        }
        let shared = data.universes.views.get_mut(&u.key).unwrap();
        shared.scope.extend([left, right]);
        shared.branches.clone_from(&u.branches);
        assert_eq!(index(&data)[0].branches.len(), 2);
        data.catalog.links.set_crossover(left, right, false);
        for part in index(&data) {
            assert_eq!(part.branches.len(), 1);
            assert!(part.ids.iter().all(|id| part.memberships.contains_key(id)));
        }
    }
}
