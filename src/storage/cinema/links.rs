use super::Title;
use crate::domain::model::{name_key, normalized_name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub chronologies: Vec<Chronology>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub episodes: Vec<EpisodeLink>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    crossovers: std::collections::BTreeSet<[Uuid; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chronology {
    pub id: Uuid,
    pub name: String,
    pub order: Vec<Uuid>,
    pub works: Vec<Work>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub id: Uuid,
    pub short: String,
    pub titles: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unresolved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpisodeLink {
    pub season: Uuid,
    pub anchor: u32,
    pub source: Uuid,
    pub episode: u32,
}

impl Work {
    pub fn display_name<'a>(&'a self, title: &'a Title) -> &'a str {
        if !title.link_name.trim().is_empty() || self.short.trim().is_empty() {
            title.name_in_links()
        } else {
            &self.short
        }
    }
}

impl Chronology {
    fn work(&self, title: Uuid) -> Option<&Work> {
        self.works.iter().find(|work| work.titles.contains(&title))
    }

    pub fn ordered_parts<'a>(&'a self, work: &'a Work) -> impl Iterator<Item = Uuid> + 'a {
        self.order
            .iter()
            .copied()
            .filter(|id| work.titles.contains(id))
    }

    pub fn ordered_works(&self) -> impl Iterator<Item = &Work> {
        let mut seen = HashSet::new();
        self.order
            .iter()
            .filter_map(move |title| self.work(*title).filter(|work| seen.insert(work.id)))
    }

    pub fn runs(&self, mut visible: impl FnMut(Uuid) -> bool) -> Vec<(&Work, Uuid)> {
        let mut runs = Vec::new();
        for title in self.order.iter().copied().filter(|id| visible(*id)) {
            if let Some(work) = self.work(title)
                && runs
                    .last()
                    .is_none_or(|(previous, _): &(&Work, Uuid)| previous.id != work.id)
            {
                runs.push((work, title));
            }
        }
        runs
    }
}

impl Links {
    fn episode_membership(&self) -> impl Fn(&EpisodeLink) -> bool + use<> {
        let mut owner = HashMap::new();
        if !self.episodes.is_empty() {
            for c in &self.chronologies {
                owner.extend(c.order.iter().map(|&id| (id, c.id)));
            }
        }
        move |e| {
            owner
                .get(&e.season)
                .is_some_and(|id| Some(id) == owner.get(&e.source))
        }
    }

    pub(super) fn valid_episodes(&self, titles: &BTreeMap<Uuid, Title>) -> bool {
        let same_chronology = self.episode_membership();
        let mut unique = HashSet::new();
        self.episodes.iter().all(|e| {
            e.source != e.season
                && e.anchor > 0
                && e.episode > 0
                && same_chronology(e)
                && unique.insert((e.season, e.source, e.episode))
                && titles
                    .get(&e.season)
                    .is_some_and(|t| !t.film && t.episodes.is_some_and(|n| e.anchor <= n))
                && titles
                    .get(&e.source)
                    .is_some_and(|t| t.episodes.is_some_and(|n| e.episode <= n))
        })
    }

    pub(super) fn prune_episodes(&mut self) {
        let same_chronology = self.episode_membership();
        self.episodes.retain(same_chronology);
    }

    pub(crate) fn crossover_pairs(&self) -> impl Iterator<Item = [Uuid; 2]> + '_ {
        self.crossovers.iter().copied()
    }
    pub fn related(&self, owner: Uuid) -> impl Iterator<Item = &Chronology> {
        self.crossovers.iter().filter_map(move |pair| {
            let other = if pair[0] == owner {
                pair[1]
            } else if pair[1] == owner {
                pair[0]
            } else {
                return None;
            };
            self.chronologies.iter().find(|c| c.id == other)
        })
    }

    pub fn set_crossover(&mut self, owner: Uuid, other: Uuid, enabled: bool) -> bool {
        if owner == other
            || ![owner, other]
                .iter()
                .all(|id| self.chronologies.iter().any(|c| c.id == *id))
        {
            return false;
        }
        let mut pair = [owner, other];
        pair.sort();
        if enabled {
            self.crossovers.insert(pair)
        } else {
            self.crossovers.remove(&pair)
        }
    }

    pub(super) fn prune_crossovers(&mut self) {
        self.crossovers.retain(|edge| {
            edge.iter()
                .all(|id| self.chronologies.iter().any(|c| c.id == *id))
        });
    }
    pub fn is_empty(&self) -> bool {
        self.chronologies.is_empty()
    }

    pub fn find(&self, title: Uuid) -> Option<(&Chronology, &Work)> {
        let chronology = self
            .chronologies
            .iter()
            .find(|c| c.order.contains(&title))?;
        Some((chronology, chronology.work(title)?))
    }

    fn index(&self, title: Uuid) -> Option<usize> {
        self.chronologies
            .iter()
            .position(|c| c.order.contains(&title))
    }

    fn unique_name(&self, value: &str) -> String {
        let base: String = normalized_name(value).chars().take(84).collect();
        let base = if base.is_empty() {
            "Хронология"
        } else {
            &base
        };
        let names: HashSet<_> = self
            .chronologies
            .iter()
            .map(|c| name_key(&c.name))
            .collect();
        if !names.contains(&name_key(base)) {
            return base.into();
        }
        (2..)
            .map(|number| format!("{base} ({number})"))
            .find(|name| !names.contains(&name_key(name)))
            .unwrap()
    }

    fn standalone(&mut self, name: &str, work: Work, order: Vec<Uuid>) {
        let name = self.unique_name(name);
        self.chronologies.push(Chronology {
            id: Uuid::new_v4(),
            name,
            order,
            works: vec![work],
        });
    }

    fn ensure(&mut self, title: Uuid, name: &str) -> usize {
        if let Some(index) = self.index(title) {
            return index;
        }
        self.standalone(
            name,
            Work {
                id: Uuid::new_v4(),
                short: String::new(),
                titles: vec![title],
                unresolved: false,
            },
            vec![title],
        );
        self.chronologies.len() - 1
    }

    pub fn prepare(&mut self, title: Uuid, name: &str) {
        self.ensure(title, name);
    }

    pub fn rename(&mut self, title: Uuid, name: &str) -> Result<(), &'static str> {
        let index = self.index(title).ok_or("Хронология не найдена")?;
        let name = normalized_name(name);
        let key = name_key(&name);
        if !key.is_empty()
            && self
                .chronologies
                .iter()
                .enumerate()
                .any(|(i, c)| i != index && name_key(&c.name) == key)
        {
            return Err("Хронология с таким названием уже есть.");
        }
        if name.chars().count() > 96 {
            return Err("Название хронологии должно содержать до 96 символов.");
        }
        self.chronologies[index].name = name;
        Ok(())
    }

    pub fn set_short(&mut self, title: Uuid, name: &str, short: &str) -> bool {
        let short = normalized_name(short);
        if short.is_empty() && self.index(title).is_none() {
            return false;
        }
        let index = self.ensure(title, name);
        let work = self.chronologies[index]
            .works
            .iter_mut()
            .find(|w| w.titles.contains(&title))
            .unwrap();
        let changed = work.short != short;
        work.short = short;
        changed
    }

    fn take_work(&mut self, index: usize, work: Uuid) -> Option<(Work, Vec<Uuid>)> {
        let chronology = &mut self.chronologies[index];
        let at = chronology.works.iter().position(|w| w.id == work)?;
        let work = chronology.works.remove(at);
        let order = chronology
            .order
            .iter()
            .copied()
            .filter(|id| work.titles.contains(id))
            .collect();
        chronology.order.retain(|id| !work.titles.contains(id));
        if chronology.order.is_empty() {
            let removed = self.chronologies.remove(index);
            self.crossovers.retain(|pair| !pair.contains(&removed.id));
        }
        Some((work, order))
    }

    pub fn add_work(&mut self, anchor: Uuid, anchor_name: &str, other: Uuid) -> bool {
        if anchor == other
            || self
                .index(other)
                .is_some_and(|i| Some(i) == self.index(anchor))
        {
            return false;
        }
        let (work, order) = if let Some((c, w)) = self.find(other) {
            let (index, work) = (self.index(c.order[0]).unwrap(), w.id);
            self.take_work(index, work).unwrap()
        } else {
            (
                Work {
                    id: Uuid::new_v4(),
                    short: String::new(),
                    titles: vec![other],
                    unresolved: false,
                },
                vec![other],
            )
        };
        let index = self.ensure(anchor, anchor_name);
        self.chronologies[index].works.push(work);
        self.chronologies[index].order.extend(order);
        self.prune_episodes();
        true
    }

    pub fn can_add_part(&self, anchor: Uuid, other: Uuid) -> bool {
        if anchor == other {
            return false;
        }
        self.find(other).is_none_or(|(_, work)| {
            work.titles.len() == 1 && self.find(anchor).is_none_or(|(_, own)| own.id != work.id)
        })
    }

    pub fn add_part(&mut self, anchor: Uuid, anchor_name: &str, other: Uuid) -> bool {
        if !self.can_add_part(anchor, other) {
            return false;
        }
        let same_timeline = self
            .index(anchor)
            .is_some_and(|i| self.index(other) == Some(i));
        if same_timeline {
            let index = self.index(anchor).unwrap();
            let chronology = &mut self.chronologies[index];
            chronology
                .works
                .retain(|work| !work.titles.contains(&other));
        } else if let Some(index) = self.index(other) {
            let id = self.chronologies[index].work(other).unwrap().id;
            self.take_work(index, id);
        }
        let index = self.ensure(anchor, anchor_name);
        let chronology = &mut self.chronologies[index];
        let work = chronology
            .works
            .iter_mut()
            .find(|work| work.titles.contains(&anchor))
            .unwrap();
        if !same_timeline {
            let at = chronology
                .order
                .iter()
                .rposition(|id| work.titles.contains(id))
                .unwrap()
                + 1;
            chronology.order.insert(at, other);
        }
        work.titles.push(other);
        work.unresolved = false;
        self.prune_episodes();
        true
    }

    pub fn unlink_work(&mut self, anchor: Uuid, work: Uuid, name: &str) -> bool {
        let Some(index) = self.index(anchor) else {
            return false;
        };
        if self.chronologies[index].works.len() == 1 {
            return false;
        }
        let Some((mut work, order)) = self.take_work(index, work) else {
            return false;
        };
        work.unresolved = false;
        self.standalone(name, work, order);
        self.prune_episodes();
        true
    }

    pub fn unlink_part(&mut self, anchor: Uuid, title: Uuid) -> bool {
        let Some(index) = self
            .index(anchor)
            .filter(|index| Some(*index) == self.index(title))
        else {
            return false;
        };
        let chronology = &mut self.chronologies[index];
        let Some(work) = chronology
            .works
            .iter_mut()
            .find(|work| work.titles.contains(&title) && work.titles.len() > 1)
        else {
            return false;
        };
        work.titles.retain(|id| *id != title);
        chronology.order.retain(|id| *id != title);
        self.prune_episodes();
        true
    }

    pub fn move_in_order(&mut self, anchor: Uuid, title: Uuid, up: bool) -> bool {
        let Some(index) = self.index(anchor) else {
            return false;
        };
        let order = &mut self.chronologies[index].order;
        let Some(from) = order.iter().position(|id| *id == title) else {
            return false;
        };
        let Some(to) = neighbor(from, order.len(), up) else {
            return false;
        };
        order.swap(from, to);
        true
    }

    pub fn move_part(&mut self, anchor: Uuid, part: Uuid, up: bool) -> bool {
        let Some(index) = self
            .index(anchor)
            .filter(|index| Some(*index) == self.index(part))
        else {
            return false;
        };
        let chronology = &mut self.chronologies[index];
        let Some(work) = chronology.work(part) else {
            return false;
        };
        let indices: Vec<_> = chronology
            .order
            .iter()
            .enumerate()
            .filter_map(|(i, id)| work.titles.contains(id).then_some(i))
            .collect();
        let from = indices
            .iter()
            .position(|index| chronology.order[*index] == part)
            .unwrap();
        let Some(to) = neighbor(from, indices.len(), up) else {
            return false;
        };
        chronology.order.swap(indices[from], indices[to]);
        true
    }

    pub fn move_work(&mut self, anchor: Uuid, work: Uuid, up: bool) -> bool {
        let Some(index) = self.index(anchor) else {
            return false;
        };
        let chronology = &mut self.chronologies[index];
        let ordered: Vec<_> = chronology.ordered_works().collect();
        let Some(from) = ordered.iter().position(|w| w.id == work) else {
            return false;
        };
        let Some(to) = neighbor(from, ordered.len(), up) else {
            return false;
        };
        let moving = ordered[from].titles.clone();
        let other = ordered[to].titles.clone();
        let parts: Vec<_> = chronology
            .order
            .iter()
            .copied()
            .filter(|id| moving.contains(id))
            .collect();
        chronology.order.retain(|id| !moving.contains(id));
        let at = if up {
            chronology
                .order
                .iter()
                .position(|id| other.contains(id))
                .unwrap()
        } else {
            chronology
                .order
                .iter()
                .rposition(|id| other.contains(id))
                .unwrap()
                + 1
        };
        chronology.order.splice(at..at, parts);
        true
    }

    pub fn legacy(groups: &[Vec<Uuid>], titles: &BTreeMap<Uuid, Title>) -> Self {
        let mut links = Self::default();
        for order in groups {
            let mut series = BTreeMap::<(String, bool), usize>::new();
            let mut works: Vec<Work> = Vec::new();
            for id in order {
                let title = &titles[id];
                let key = name_key(&title.series);
                if !key.is_empty()
                    && let Some(&index) = series.get(&(key.clone(), title.film))
                {
                    works[index].titles.push(*id);
                    continue;
                }
                if !key.is_empty() {
                    series.insert((key.clone(), title.film), works.len());
                }
                works.push(Work {
                    id: Uuid::new_v4(),
                    short: String::new(),
                    titles: vec![*id],
                    unresolved: key.is_empty() && !title.film,
                });
            }
            let first = &titles[&order[0]];
            let name = links.unique_name(if first.series.trim().is_empty() {
                &first.name
            } else {
                &first.series
            });
            links.chronologies.push(Chronology {
                id: Uuid::new_v4(),
                name,
                order: order.clone(),
                works,
            });
        }
        links
    }

    pub(super) fn valid(&self, titles: &HashSet<Uuid>) -> bool {
        let mut chronology_ids = HashSet::new();
        let mut work_ids = HashSet::new();
        let mut names = HashSet::new();
        let mut members = HashSet::new();
        self.chronologies.iter().all(|chronology| {
            let key = name_key(&chronology.name);
            let order: HashSet<_> = chronology.order.iter().copied().collect();
            !order.is_empty()
                && order.len() == chronology.order.len()
                && !chronology.id.is_nil()
                && chronology_ids.insert(chronology.id)
                && chronology.name == normalized_name(&chronology.name)
                && chronology.name.chars().count() <= 96
                && (key.is_empty() || names.insert(key))
                && order
                    .iter()
                    .all(|id| titles.contains(id) && members.insert(*id))
                && {
                    let mut assigned = HashSet::new();
                    chronology.works.iter().all(|work| {
                        !work.id.is_nil()
                            && work_ids.insert(work.id)
                            && !work.titles.is_empty()
                            && (!work.unresolved || work.titles.len() == 1)
                            && work.short == normalized_name(&work.short)
                            && work.short.chars().count() <= 64
                            && work.titles.iter().all(|id| assigned.insert(*id))
                    }) && assigned == order
                }
        }) && self
            .crossovers
            .iter()
            .all(|[a, b]| a < b && chronology_ids.contains(a) && chronology_ids.contains(b))
    }
}

pub fn neighbor(index: usize, count: usize, up: bool) -> Option<usize> {
    if up {
        index.checked_sub(1)
    } else {
        (index + 1 < count).then_some(index + 1)
    }
}

#[cfg(test)]
mod crossover_tests {
    use super::*;

    #[test]
    fn direct_links_survive_reload_without_combining_orders() {
        let mut links = Links::default();
        let titles = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        for (id, name) in titles
            .into_iter()
            .zip(["Квартет", "Повелитель", "Коносуба"])
        {
            links.prepare(id, name);
        }
        let [quartet, overlord, konosuba] = titles.map(|id| links.find(id).unwrap().0.id);
        assert!(links.set_crossover(quartet, overlord, true));
        assert!(links.set_crossover(konosuba, quartet, true));
        assert!(!links.set_crossover(overlord, quartet, true));
        assert!(!links.set_crossover(quartet, quartet, true));
        let mut loaded: Links =
            serde_json::from_slice(&serde_json::to_vec(&links).unwrap()).unwrap();
        assert_eq!(loaded.related(quartet).count(), 2);
        assert_eq!(loaded.related(overlord).next().unwrap().order, [titles[0]]);
        assert_eq!(loaded.related(konosuba).count(), 1);
        assert!(loaded.add_work(titles[0], "Квартет", titles[1]));
        assert_eq!(loaded.related(quartet).count(), 1);
        assert!(loaded.valid(&titles.into_iter().collect()));
    }
}
