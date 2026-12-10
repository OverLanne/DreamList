//! A rebuildable JSONL reading index and revision-checked factual updates.
use super::*;
use crate::domain::ids::LibraryId;
use serde_json::{Value, json};

pub const PATH: &str = ".dreamlist/cinema-review.jsonl";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub source: String,
    pub checked_at: NaiveDate,
    #[serde(default)]
    pub published_at: Option<NaiveDate>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectReview {
    pub announced: bool,
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub external_ids: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub official_url: Option<String>,
    pub evidence: Option<Evidence>,
}

impl Cinema {
    fn review_rows(&self) -> Vec<Value> {
        let mut rows = Vec::new();
        let mut projects = BTreeMap::<Uuid, (&str, Vec<Uuid>)>::new();
        let trash: HashSet<_> = self.catalog.trash.iter().copied().collect();
        let mut membership = HashMap::new();
        for c in &self.links().chronologies {
            let works: HashMap<_, _> = c
                .works
                .iter()
                .flat_map(|work| work.titles.iter().map(move |id| (*id, work)))
                .collect();
            let mut counts = HashMap::new();
            for id in &c.order {
                if let Some(&work) = works.get(id) {
                    let part = counts.entry(work.id).or_insert(0usize);
                    *part += 1;
                    membership.insert(*id, (c, work, *part));
                }
            }
        }
        let project_id = |id: Uuid| membership.get(&id).map_or(id, |(c, _, _)| c.id);
        let mut announced_projects: HashSet<_> = self
            .catalog
            .project_reviews
            .iter()
            .filter(|(_, p)| p.announced)
            .map(|(id, _)| *id)
            .collect();
        for t in self
            .titles
            .values()
            .filter(|t| !trash.contains(&t.id) && (t.upcoming || t.announced))
        {
            announced_projects.insert(project_id(t.id));
        }
        for title in self.titles.values().filter(|t| !trash.contains(&t.id)) {
            let link = membership.get(&title.id).copied();
            let (project, name) = link.map_or((title.id, title.name.as_str()), |(c, _, _)| {
                (c.id, c.name.as_str())
            });
            projects
                .entry(project)
                .or_insert_with(|| (name, Vec::new()))
                .1
                .push(title.id);
            let mut row = json!({"kind":"title","id":title.id,"name":title.name,"project_id":project,
                "work_id":link.map(|(_,w,_)|w.id),"work_name":link.map(|(c,w,_)|self.work_name(c,w)),
                "part":link.map(|(_,_,part)|part),
                "format":title.format_label(),"category":title.category,"premiere":title.premiere,"end":title.end,
                "release":title.release,"upcoming":title.upcoming,"announced":title.announced,
                "project_has_announcement":announced_projects.contains(&project),"evidence":title.review,"updated":title.updated});
            row["revision"] = json!(transaction::hash(row.to_string().as_bytes()));
            rows.push(row);
        }
        for (id, (name, members)) in projects {
            let review = self
                .catalog
                .project_reviews
                .get(&id)
                .cloned()
                .unwrap_or_default();
            let announced = announced_projects.contains(&id);
            let mut row = json!({"kind":"project","id":id,"name":name,"title_ids":members,
                "has_announcement":announced,"announced":review.announced,"state":review.state,"aliases":review.aliases,"external_ids":review.external_ids,"official_url":review.official_url,"evidence":review.evidence});
            row["revision"] = json!(transaction::hash(row.to_string().as_bytes()));
            rows.push(row);
        }
        rows
    }

    pub(super) fn review_bytes(&self, library: LibraryId) -> Result<Vec<u8>> {
        let header = json!({"kind":"library","version":1,"library_id":library});
        let mut bytes = Vec::new();
        for row in std::iter::once(header).chain(self.review_rows()) {
            serde_json::to_writer(&mut bytes, &row)?;
            bytes.push(b'\n');
        }
        Ok(bytes)
    }
}

impl Library {
    pub(super) fn refresh_cinema_review(&self, data: &mut Cinema) -> Result<()> {
        let path = checked_path(self.root(), PATH)?;
        let before = if path.try_exists()? {
            Some(transaction::hash_file(&path)?)
        } else {
            None
        };
        let bytes = data.review_bytes(self.manifest().id)?;
        let digest = transaction::hash(&bytes);
        if before.as_ref() != Some(&digest) {
            transaction::commit_checked(
                self.root(),
                vec![WriteFile {
                    path: PATH.into(),
                    bytes,
                }],
                &HashMap::from([(PATH.into(), before)]),
                |_| {},
            )?;
        }
        data.hashes.insert(PATH.into(), Some(digest));
        Ok(())
    }

    pub fn apply_cinema_review(&self, input: &[u8]) -> Result<Vec<String>> {
        let batch: Batch = serde_json::from_slice(input)?;
        if batch.library_id != self.manifest().id {
            return Err("Пакет относится к другой библиотеке".into());
        }
        let old = self.cinema()?;
        let mut next = old.clone();
        let revisions: HashMap<_, _> = old
            .review_rows()
            .into_iter()
            .map(|r| {
                (
                    (
                        r["kind"].as_str().unwrap().to_owned(),
                        r["id"].as_str().unwrap().to_owned(),
                    ),
                    r["revision"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let mut seen = HashSet::new();
        let mut conflicts = vec![];
        for item in batch.changes {
            let key = (item.kind.clone(), item.id.to_string());
            if !seen.insert(key.clone()) {
                return Err("Запись повторяется в пакете".into());
            }
            if revisions.get(&key) != Some(&item.revision) {
                conflicts.push(format!("{} {}", item.kind, item.id));
                continue;
            }
            if !["https://", "http://"].iter().any(|p| {
                item.evidence
                    .source
                    .strip_prefix(p)
                    .is_some_and(|s| !s.is_empty() && !s.starts_with('/'))
            }) || item.evidence.source.contains(char::is_whitespace)
                || item
                    .evidence
                    .published_at
                    .is_some_and(|d| d > item.evidence.checked_at)
            {
                return Err("Проверьте ссылку на источник и даты проверки".into());
            }
            match item.kind.as_str() {
                "title"
                    if item.state.is_none()
                        && item.aliases.is_none()
                        && item.external_ids.is_none()
                        && item.official_url.is_none() =>
                {
                    let t = next.titles.get_mut(&item.id).ok_or("Тайтл отсутствует")?;
                    if let Some(v) = item.upcoming {
                        t.upcoming = v;
                    }
                    if let Some(v) = item.announced {
                        t.announced = v;
                    }
                    if let Some(v) = item.premiere {
                        t.premiere = v;
                    }
                    if let Some(v) = item.end {
                        t.end = v;
                    }
                    t.review = Some(item.evidence);
                    t.updated = chrono::Utc::now();
                }
                "project"
                    if item.upcoming.is_none() && item.premiere.is_none() && item.end.is_none() =>
                {
                    let p = next.catalog.project_reviews.entry(item.id).or_default();
                    if let Some(v) = item.announced {
                        p.announced = v;
                    }
                    if let Some(v) = item.aliases {
                        p.aliases = v;
                    }
                    if let Some(v) = item.external_ids {
                        p.external_ids = v;
                    }
                    if let Some(v) = item.official_url {
                        p.official_url = (!v.is_empty()).then_some(v);
                    }
                    if let Some(v) = item.state {
                        if ![
                            labels::PRODOLZHAETSYA,
                            labels::ZAVERSHYON,
                            labels::PREKRASHCHYON,
                            labels::AVTOMATICHESKI,
                        ]
                        .contains(&v.as_str())
                        {
                            return Err("Неизвестное состояние проекта".into());
                        }
                        p.state = (v != labels::AVTOMATICHESKI).then_some(v);
                    }
                    p.evidence = Some(item.evidence);
                }
                _ => return Err("Поля пакета не соответствуют типу записи".into()),
            }
        }
        self.save_cinema(&old, next, None)?;
        Ok(conflicts)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    library_id: LibraryId,
    changes: Vec<Change>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    kind: String,
    id: Uuid,
    revision: String,
    evidence: Evidence,
    upcoming: Option<bool>,
    announced: Option<bool>,
    premiere: Option<String>,
    end: Option<String>,
    state: Option<String>,
    aliases: Option<Vec<String>>,
    external_ids: Option<BTreeMap<String, String>>,
    official_url: Option<String>,
}
