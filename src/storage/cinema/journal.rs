//! Private metadata is separate from the public title manifests and review exports.
use super::*;
use chrono::Local;
use std::collections::BTreeSet;

// Keep the on-disk unit in minutes, including legacy integer values.
// Internally one tick is six seconds, so totals never accumulate float error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runtime(u16);
impl Runtime {
    pub fn ticks(self) -> u64 {
        u64::from(self.0)
    }
}
impl std::fmt::Display for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0 / 10)?;
        if !self.0.is_multiple_of(10) {
            write!(f, ",{}", self.0 % 10)?;
        }
        Ok(())
    }
}
impl std::str::FromStr for Runtime {
    type Err = &'static str;
    fn from_str(input: &str) -> std::result::Result<Self, Self::Err> {
        const ERR: &str = "Введите от 0,1 до 1440 минут с точностью до десятых";
        let s = input.trim();
        let (whole, part) = s.split_once([',', '.']).unwrap_or((s, "0"));
        if whole.is_empty()
            || !whole.bytes().all(|c| c.is_ascii_digit())
            || part.len() != 1
            || !part.as_bytes()[0].is_ascii_digit()
        {
            return Err(ERR);
        }
        whole
            .parse::<u16>()
            .ok()
            .and_then(|m| m.checked_mul(10))
            .and_then(|m| m.checked_add(u16::from(part.as_bytes()[0] - b'0')))
            .filter(|v| (1..=14400).contains(v))
            .map(Self)
            .ok_or(ERR)
    }
}
impl Serialize for Runtime {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        if self.0.is_multiple_of(10) {
            s.serialize_u16(self.0 / 10)
        } else {
            s.serialize_f64(f64::from(self.0) / 10.)
        }
    }
}
impl<'de> Deserialize<'de> for Runtime {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        f64::deserialize(d)?
            .to_string()
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub replay: Option<Uuid>,
    pub replay_active: bool,
    pub aliases: String,
    pub note: String,
    pub minutes: Option<Runtime>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub episode_minutes: BTreeMap<u32, Runtime>,
    pub history: Vec<Visit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<Uuid>,
    pub date: NaiveDate,
    pub first: u32,
    pub last: u32,
    pub repeat: bool,
    pub film: bool,
    pub minutes: Option<Runtime>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub custom_time: bool,
}

impl Visit {
    pub fn timing(&self, profile: &Profile) -> (u64, u64) {
        profile.timing(
            self.first,
            self.last,
            self.minutes,
            self.film || self.custom_time,
        )
    }
    pub fn count(&self) -> u64 {
        u64::from(self.last) + 1 - u64::from(self.first)
    }
}

impl Title {
    pub fn viewing_changed(&self, old: &Title) -> bool {
        if self.film {
            self.watched_films() != old.watched_films()
        } else {
            self.seen != old.seen || self.episode_exceptions != old.episode_exceptions
        }
    }
    pub fn replay_ready(&self) -> bool {
        !self.film
            && self.episodes.is_some_and(|n| n > 0 && self.seen == n)
            && self.next_episode().is_none()
    }
}

impl Profile {
    // Return exact tenths and the number of episodes without a duration.
    pub fn timing(&self, first: u32, last: u32, base: Option<Runtime>, fixed: bool) -> (u64, u64) {
        let mut remaining = u64::from(last) + 1 - u64::from(first);
        let mut time = 0;
        if !fixed {
            for (_, length) in self.episode_minutes.range(first..=last) {
                remaining -= 1;
                time += length.ticks();
            }
        }
        match base {
            Some(n) => (time + remaining * n.ticks(), 0),
            None => (time, remaining),
        }
    }

    pub fn replay_marks(&self) -> BTreeSet<u32> {
        self.replay_marks_through(u32::MAX)
    }
    pub(crate) fn replay_marks_through(&self, last: u32) -> BTreeSet<u32> {
        let Some(round) = self.replay else {
            return BTreeSet::new();
        };
        self.history
            .iter()
            .filter(|v| v.replay == Some(round) && v.first <= last)
            .map(|v| v.first)
            .collect()
    }
    pub fn switch_replay(&mut self, t: &Title) -> bool {
        if !t.replay_ready() {
            return false;
        }
        if !self.replay_active
            && (self.replay.is_none() || self.replay_marks_through(t.seen).len() == t.seen as usize)
        {
            self.replay = Some(Uuid::new_v4());
        }
        self.replay_active = !self.replay_active;
        true
    }
    pub fn mark_replay(&mut self, t: &Title, n: u32) -> bool {
        if !self.replay_active || self.replay.is_none() || !t.replay_ready() || n == 0 || n > t.seen
        {
            return false;
        }
        if let Some(i) = self
            .history
            .iter()
            .position(|v| v.replay == self.replay && v.first == n)
        {
            self.history.remove(i);
        } else {
            self.history.push(Visit {
                date: Local::now().date_naive(),
                first: n,
                last: n,
                repeat: true,
                film: false,
                minutes: self.minutes,
                custom_time: false,
                replay: self.replay,
            });
        }
        true
    }

    pub(super) fn validate(&self) -> Result<()> {
        if (self.replay_active && self.replay.is_none())
            || self.episode_minutes.contains_key(&0)
            || self.history.iter().any(|v| {
                (v.replay.is_some() && (!v.repeat || v.film || v.first != v.last))
                    || v.first == 0
                    || v.last < v.first
                    || (v.film && v.last != 1)
            })
        {
            return Err("Некорректная запись истории просмотров".into());
        }
        Ok(())
    }

    // One interval per consecutive run, even for bulk completion of very long seasons.
    fn remove_range(&mut self, first: u32, last: u32, film: bool) {
        let mut keep = Vec::new();
        for mut v in self.history.drain(..) {
            if v.repeat || v.film != film || v.last < first || v.first > last {
                keep.push(v);
                continue;
            }
            if v.first < first {
                keep.push(Visit {
                    last: first - 1,
                    ..v.clone()
                });
            }
            if v.last > last {
                v.first = last + 1;
                keep.push(v);
            }
        }
        self.history = keep;
    }

    pub fn add(&mut self, visit: Visit) {
        if !visit.repeat {
            self.remove_range(visit.first, visit.last, visit.film);
        }
        self.history.push(visit);
    }

    // Subtract dated first views from the actual marks without expanding long seasons.
    // These ranges are shown only in the title history, never charged to today's stats.
    pub fn undated(t: &Title, history: &[Visit]) -> Vec<(u32, u32)> {
        let mut cuts = BTreeSet::from([1u64]);
        Self::boundaries(t, &mut cuts);
        let mut dated: Vec<_> = history
            .iter()
            .filter(|v| !v.repeat && v.film == t.film)
            .map(|v| (v.first, v.last))
            .collect();
        dated.sort_unstable();
        for &(a, b) in &dated {
            cuts.extend([u64::from(a), u64::from(b) + 1]);
        }
        let mut dated = dated.into_iter().peekable();
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for (&start, &end) in cuts.iter().zip(cuts.iter().skip(1)) {
            let first = start as u32;
            while dated.peek().is_some_and(|&(_, b)| b < first) {
                dated.next();
            }
            if dated.peek().is_some_and(|&(a, _)| a <= first) || !Self::watched(t, first) {
                continue;
            }
            let last = (end - 1) as u32;
            if let Some((_, prev)) = ranges.last_mut()
                && prev.checked_add(1) == Some(first)
            {
                *prev = last;
            } else {
                ranges.push((first, last));
            }
        }
        ranges
    }
    fn watched(t: &Title, n: u32) -> bool {
        if t.film {
            t.status == WATCHED && n == 1
        } else {
            t.watched_episode(n)
        }
    }
    fn boundaries(t: &Title, cuts: &mut BTreeSet<u64>) {
        if t.film {
            cuts.insert(2);
            return;
        }
        cuts.insert(u64::from(t.seen) + 1);
        for &n in &t.episode_exceptions {
            cuts.extend([u64::from(n), u64::from(n) + 1]);
        }
    }
    pub fn progress(&mut self, old: &Title, new: &Title) {
        if old.film != new.film {
            return;
        }
        let mut cuts = BTreeSet::from([1u64]);
        Self::boundaries(old, &mut cuts);
        Self::boundaries(new, &mut cuts);
        let date = Local::now().date_naive();
        for (start, end) in cuts.iter().zip(cuts.iter().skip(1)) {
            let first = *start as u32;
            let last = (end - 1) as u32;
            match (Self::watched(old, first), Self::watched(new, first)) {
                (false, true) => self.add(Visit {
                    date,
                    first,
                    last,
                    replay: None,
                    repeat: false,
                    film: new.film,
                    minutes: self.minutes,
                    custom_time: false,
                }),
                (true, false) => self.remove_range(first, last, new.film),
                _ => {}
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    Links,
    Progress,
    Release,
    Duplicate,
}

impl Cinema {
    pub fn matches_alias(&self, id: Uuid, needle: &str) -> bool {
        self.journal
            .get(&id)
            .is_some_and(|p| crate::domain::model::name_key(&p.aliases).contains(needle))
    }

    pub fn blocked_starts(&self) -> HashSet<Uuid> {
        let mut blocked = HashSet::new();
        // A bonus title linked to an episode is only relevant after its anchor.
        for e in &self.links().episodes {
            if e.episode == 1
                && !self.catalog.trash.contains(&e.season)
                && self
                    .titles
                    .get(&e.season)
                    .is_some_and(|t| !t.watched_episode(e.anchor))
            {
                blocked.insert(e.source);
            }
        }
        let extras: HashSet<_> = self.links().episodes.iter().map(|e| e.source).collect();
        let trash: HashSet<_> = self.catalog.trash.iter().copied().collect();
        for c in &self.links().chronologies {
            for work in &c.works {
                if work.unresolved {
                    continue;
                }
                let mut pending = false;
                for id in c.ordered_parts(work) {
                    let Some(t) = self.titles.get(&id) else {
                        continue;
                    };
                    if trash.contains(&id) || extras.contains(&id) || t.film || t.is_special() {
                        continue;
                    }
                    if pending {
                        blocked.insert(id);
                    }
                    pending |= !matches!(t.status, WATCHED | REWATCHING);
                }
            }
        }
        blocked
    }

    pub fn check_titles(&self, today: NaiveDate) -> Vec<(Uuid, IssueKind, String)> {
        use crate::domain::model::name_key;
        use IssueKind::*;
        let mut issues = Vec::new();
        let mut names: HashMap<_, Vec<Uuid>> = HashMap::new();
        let mut groups: HashMap<String, Vec<Uuid>> = HashMap::new();
        let mut works = HashMap::new();
        let mut groups_by_title = HashMap::new();
        for c in &self.links().chronologies {
            for w in &c.works {
                for &id in &w.titles {
                    works.insert(id, w.id);
                    groups_by_title.insert(id, c.id);
                }
            }
        }
        for t in self.active_titles() {
            let mut warn = |kind, s: &str| issues.push((t.id, kind, s.to_owned()));
            if t.upcoming && t.premiere_due(today) {
                warn(Release, "Проверьте дату премьеры и закладку анонса");
            }
            if t.upcoming && (t.seen > 0 || matches!(t.status, WATCHED | WATCHING)) {
                warn(Release, "Есть анонс и признаки просмотра");
            }
            if !t.film
                && t.episodes
                    .is_some_and(|n| matches!(t.status, WATCHED | REWATCHING) != (n == t.seen))
            {
                warn(
                    Progress,
                    &format!(
                        "Отмечено {} из {} серий, статус «{}»",
                        t.seen,
                        t.episodes.unwrap(),
                        STATUSES[t.status]
                    ),
                );
            }
            if !t.film && t.seen > 0 && t.status == PLANNED {
                warn(Progress, "В планах уже отмечены просмотренные серии");
            }
            if (!t.premiere.is_empty() && t.premiere_date().is_none())
                || (!t.end.is_empty() && date_bound(&t.end, true).is_none())
                || t.release_years().is_some_and(|r| r.is_empty())
                || (!t.film
                    && t.premiere_date()
                        .zip(date_bound(&t.end, true))
                        .is_some_and(|(a, b)| b < a))
            {
                warn(Release, "Проверьте даты выпуска");
            }
            let name = name_key(&t.name);
            names.entry((name.clone(), t.film)).or_default().push(t.id);
            if !t.film && !t.is_special() {
                let mut base = name.as_str();
                for sep in [" сезон ", " season ", " часть "] {
                    if let Some((prefix, _)) = base.split_once(sep) {
                        base = prefix;
                    }
                }
                let base =
                    base.trim_end_matches(|ch: char| ch.is_ascii_digit() || " -—–:.".contains(ch));
                if base.chars().count() >= 3 {
                    groups.entry(base.to_owned()).or_default().push(t.id);
                }
            }
        }
        for ids in names.values().filter(|v| v.len() > 1) {
            issues.extend(
                ids.iter()
                    .map(|&id| (id, Duplicate, "Возможный дубликат названия".into())),
            );
        }
        for ids in groups.values().filter(|v| v.len() > 1) {
            let mut seen = HashSet::new();
            let mut representatives: Vec<_> = ids
                .iter()
                .copied()
                .filter(|id| seen.insert(works.get(id).copied().unwrap_or(*id)))
                .collect();
            representatives.sort_by_key(|id| &self.titles[id].name);
            if let [first, rest @ ..] = representatives.as_slice() {
                for &id in rest {
                    issues.push((
                        id,
                        Links,
                        if groups_by_title.get(&id).is_some_and(|group|Some(group)==groups_by_title.get(first)){
                            format!("В одной хронологии с «{}», но в разных произведениях. Проверьте, отдельный ли это тайтл.",self.titles[first].name)
                        }else{format!("Похожие названия. Проверьте связь с «{}»", self.titles[first].name)},
                    ));
                }
            }
        }
        for c in &self.links().chronologies {
            for w in &c.works {
                if w.unresolved
                    && let Some(id) = c
                        .ordered_parts(w)
                        .find(|id| !self.catalog.trash.contains(id))
                {
                    issues.push((id, Links, "Не подтверждено объединение сезонов".into()));
                }
                let mut previous = None;
                for id in c
                    .ordered_parts(w)
                    .filter(|id| !self.catalog.trash.contains(id))
                {
                    if let Some(n) = self.season_numbers.get(&id) {
                        let key = (n.season.get(), n.part.map_or(0, |v| v.get()));
                        if previous
                            .is_some_and(|p: (u16, u16)| key <= p || key.0 > p.0.saturating_add(1))
                        {
                            issues.push((
                                id,
                                Links,
                                "Проверьте порядок и нумерацию сезонов".into(),
                            ));
                        }
                        previous = Some(key);
                    }
                }
            }
        }
        issues.sort_by_key(|(id, _, s)| (s.clone(), self.titles[id].name.clone()));
        issues
    }
}

impl Title {
    pub fn premiere_due(&self, today: NaiveDate) -> bool {
        date_bound(&self.premiere, true).is_some_and(|d| d <= today)
    }

    fn is_special(&self) -> bool {
        self.name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| {
                matches!(
                    word,
                    "ova" | "oad" | "special" | "спешл" | "спецвыпуск" | "спецвыпуски" | "ова"
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_handles_gaps_bulk_completion_removal_and_repeats() {
        let mut t = Title::new("Сериалы".into());
        t.film = false;
        t.episodes = Some(12);
        let mut p = Profile {
            minutes: Some(Runtime(230)),
            ..Default::default()
        };
        let before = t.clone();
        assert!(t.toggle_episode(8));
        p.progress(&before, &t);
        assert_eq!(p.history[0].first, 8);
        let mut v = p.history[0].clone();
        v.repeat = true;
        p.add(v);
        let before = t.clone();
        t.set_viewing_status(WATCHED);
        p.progress(&before, &t);
        assert_eq!(p.history.iter().map(Visit::count).sum::<u64>(), 13);
        let before = t.clone();
        assert!(t.toggle_episode(3));
        p.progress(&before, &t);
        assert!(!p.history.iter().any(|v| v.first <= 3 && v.last >= 3));
        assert_eq!(p.history.iter().map(Visit::count).sum::<u64>(), 12);
        assert_eq!(
            p,
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap()
        );
    }
    #[test]
    fn journal_film_toggle_does_not_erase_rewatch() {
        let mut t = Title::new("Фильмы".into());
        let mut p = Profile::default();
        let before = t.clone();
        t.set_viewing_status(WATCHED);
        p.progress(&before, &t);
        let mut r = p.history[0].clone();
        r.repeat = true;
        p.add(r);
        p.progress(&t, &before);
        assert_eq!(p.history.len(), 1);
        assert!(p.history[0].repeat);
    }
}

#[cfg(test)]
#[test]
fn journal_transaction_roundtrip_rejects_stale_changes() {
    use crate::storage::transaction::{WriteFile, commit_checked, hash};
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    std::fs::create_dir_all(root.join(".dreamlist/staging")).unwrap();
    let profile = Profile {
        aliases: "Example".into(),
        note: "Пересмотреть".into(),
        minutes: Some(Runtime(250)),
        history: vec![],
        ..Default::default()
    };
    let entries = BTreeMap::from([(Uuid::new_v4(), profile)]);
    let bytes = serde_json::to_vec(&entries).unwrap();
    let write = || {
        vec![WriteFile {
            path: JOURNAL.into(),
            bytes: bytes.clone(),
        }]
    };
    let expected = HashMap::from([(JOURNAL.to_owned(), None)]);
    commit_checked(root, write(), &expected, |_| {}).unwrap();
    let saved = std::fs::read(root.join(JOURNAL)).unwrap();
    assert_eq!(
        serde_json::from_slice::<BTreeMap<Uuid, Profile>>(&saved).unwrap(),
        entries
    );
    let stale = HashMap::from([(JOURNAL.to_owned(), Some(hash(b"old")))]);
    assert!(commit_checked(root, write(), &stale, |_| {}).is_err());
    assert_eq!(std::fs::read(root.join(JOURNAL)).unwrap(), saved);
}

#[cfg(test)]
#[test]
fn journal_replay_keeps_first_watch_and_completed_rounds() {
    let mut t = Title::new("Сериал".into());
    t.film = false;
    let mut p = Profile {
        minutes: Some(Runtime(230)),
        ..Default::default()
    };
    t.set_series_progress(2, None);
    assert!(!p.switch_replay(&t));
    t.set_series_progress(2, Some(3));
    assert!(!p.switch_replay(&t));
    assert!(t.toggle_episode(3));
    let original = t.clone();
    assert!(p.switch_replay(&t));
    assert!(!p.mark_replay(&t, 0));
    assert!(p.mark_replay(&t, 2));
    assert_eq!(p.history.len(), 1);
    assert!(p.mark_replay(&t, 2));
    assert!(p.history.is_empty());
    assert!(p.mark_replay(&t, 1));
    assert!(p.switch_replay(&t));
    assert!(!p.mark_replay(&t, 1));
    let mut p: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(p.switch_replay(&t));
    assert_eq!(p.replay_marks(), BTreeSet::from([1]));
    for n in 2..=3 {
        assert!(p.mark_replay(&t, n));
    }
    assert_eq!(p.replay_marks_through(2), BTreeSet::from([1, 2]));
    assert!(p.switch_replay(&t));
    assert!(p.switch_replay(&t));
    assert!(p.replay_marks().is_empty());
    assert!(p.mark_replay(&t, 1));
    assert_eq!(p.history.len(), 4);
    assert_eq!(original, t);
}

#[test]
fn replay_status_survives_reopening_and_legacy_journals() {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::create_for_ui(&dir.path().join("library")).unwrap();
    let old = lib.cinema().unwrap();
    let mut data = old.clone();
    let mut t = Title::new("Сериалы".into());
    t.film = false;
    t.name = "Сезон".into();
    t.set_series_progress(3, Some(3));
    let id = t.id;
    data.catalog.ids.push(id);
    data.titles.insert(id, t.clone());
    lib.save_cinema(&old, data, None).unwrap();

    // The old button wrote only the journal, leaving the manifest at WATCHED.
    let mut profile = Profile::default();
    assert!(profile.switch_replay(&t));
    assert!(profile.mark_replay(&t, 2));
    let round = profile.replay;
    fs::write(
        lib.root().join(JOURNAL),
        serde_json::to_vec(&BTreeMap::from([(id, profile)])).unwrap(),
    )
    .unwrap();
    // A legacy replay must not silently repair an unrecognized future status.
    let path = lib.root().join(manifest_path(id, false));
    let original = fs::read(&path).unwrap();
    let mut invalid = t.clone();
    invalid.status = STATUSES.len();
    fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(lib.cinema().is_err());
    fs::write(&path, original).unwrap();
    let legacy = lib.cinema().unwrap();
    assert_eq!(legacy.titles[&id].status, REWATCHING);
    let mut off = legacy.clone();
    off.titles.get_mut(&id).unwrap().set_viewing_status(WATCHED);
    lib.save_cinema(&legacy, off, None).unwrap();
    let paused = lib.cinema().unwrap();
    assert!(!paused.journal[&id].replay_active);
    let mut on = paused.clone();
    on.titles
        .get_mut(&id)
        .unwrap()
        .set_viewing_status(REWATCHING);
    lib.save_cinema(&paused, on, None).unwrap();
    let reopened = lib.cinema().unwrap();
    assert_eq!(reopened.titles[&id].status, REWATCHING);
    assert_eq!(reopened.titles[&id].seen, 3);
    assert!(reopened.journal[&id].replay_active);
    assert_eq!(reopened.journal[&id].replay, round);
    assert_eq!(reopened.journal[&id].replay_marks(), BTreeSet::from([2]));
}
