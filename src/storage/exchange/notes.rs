use super::*;
use crate::domain::{
    ids::*,
    model::{CardManifest, Catalog, SCHEMA, Tab, Tag, name_key, normalized_name, normalized_title},
    rich_text::Document,
};
use crate::storage::transaction::{self, WriteFile};
use chrono::{DateTime, FixedOffset, Utc};
use std::collections::HashSet;
pub(super) fn records(lib: &Library) -> Result<Vec<Record>> {
    let ids = lib.indexed_card_ids()?;
    let numbers: HashMap<_, _> = ids.iter().enumerate().map(|(i, id)| (*id, i + 1)).collect();
    let mut rows = Vec::new();
    for id in ids {
        let snap = lib.read_card(id)?;
        let card = snap.card();
        let m = &card.manifest;
        let mut r = Record {
            source: id.to_string(),
            groups: m
                .tabs
                .iter()
                .filter_map(|id| {
                    lib.catalog()
                        .tabs
                        .iter()
                        .find(|v| v.id == *id)
                        .map(|v| v.name.clone())
                })
                .collect(),
            ..Default::default()
        };
        r.put("ID", numbers[&id]);
        r.put("Название", m.title.as_deref().unwrap_or(""));
        r.put("Дата", m.dream_at.to_rfc3339());
        r.put("Описание", card.description.plain());
        let comments = lib
            .read_notes(id)?
            .items
            .into_iter()
            .map(|n| n.document.plain())
            .collect::<Vec<_>>();
        r.put(
            "Комментарий",
            if comments.is_empty() {
                card.note.clone()
            } else {
                comments.join("\n\n")
            },
        );
        r.put("Коллекции", serde_json::to_string(&r.groups)?);
        r.put(
            "Теги",
            serde_json::to_string(
                &m.tags
                    .iter()
                    .filter_map(|id| {
                        lib.catalog()
                            .tags
                            .iter()
                            .find(|t| t.id == *id)
                            .map(|t| &t.name)
                    })
                    .collect::<Vec<_>>(),
            )?,
        );
        r.put(
            "Связи",
            serde_json::to_string(
                &m.outgoing
                    .iter()
                    .filter_map(|id| numbers.get(id))
                    .collect::<Vec<_>>(),
            )?,
        );
        r.media = m
            .media
            .iter()
            .map(|v| (format!("{id}/{}", v.path), v.original_name.clone()))
            .collect();
        rows.push(r)
    }
    Ok(rows)
}
fn list<T: serde::de::DeserializeOwned>(r: &Record, k: &str) -> Result<Vec<T>> {
    let s = r.get(k);
    if s.is_empty() {
        Ok(vec![])
    } else {
        Ok(serde_json::from_str(s).map_err(|e| format!("ID {}, {k}: {e}", r.get("ID")))?)
    }
}
pub(super) fn links(r: &Record) -> Result<Vec<u64>> {
    list(r, "Связи")
}
fn names(r: &Record, k: &str) -> Result<Vec<String>> {
    let names = list::<String>(r, k)?
        .iter()
        .map(|s| normalized_name(s))
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    if names
        .iter()
        .any(|s| s.is_empty() || !seen.insert(name_key(s)))
    {
        return Err(format!("ID {}, {k}: пустое или повторное имя", r.get("ID")).into());
    }
    Ok(names)
}
pub(super) fn validate(rows: &[Record]) -> Result<()> {
    let ids: HashSet<_> = rows.iter().map(|r| r.get("ID")).collect();
    for r in rows {
        let id = r.get("ID");
        r.get("Дата")
            .parse::<DateTime<FixedOffset>>()
            .map_err(|_| format!("ID {id}: укажите дату со временем и часовым поясом"))?;
        if ["Название", "Описание", "Комментарий"]
            .iter()
            .all(|k| r.get(k).trim().is_empty())
        {
            return Err(format!("ID {id}: полностью пустая заметка").into());
        }
        names(r, "Коллекции")?;
        names(r, "Теги")?;
        let mut used = HashSet::new();
        for n in links(r)? {
            let target = n.to_string();
            if target == id || !ids.contains(target.as_str()) || !used.insert(n) {
                return Err(format!("ID {id}: недопустимая связь с {n}").into());
            }
        }
    }
    Ok(())
}
fn memberships(r: &Record, c: &mut Catalog) -> Result<(Vec<TabId>, Vec<TagId>)> {
    let mut tabs = Vec::new();
    for name in names(r, "Коллекции")? {
        let key = name_key(&name);
        let id = if let Some(t) = c.tabs.iter().find(|t| t.key == key) {
            t.id
        } else {
            let id = TabId::new();
            c.tabs.push(Tab { id, name, key });
            id
        };
        tabs.push(id)
    }
    let mut tags = Vec::new();
    for name in names(r, "Теги")? {
        let key = name_key(&name);
        let id = if let Some(t) = c.tags.iter().find(|t| t.key == key) {
            t.id
        } else {
            let id = TagId::new();
            c.tags.push(Tag {
                id,
                name,
                key,
                color: None,
            });
            id
        };
        tags.push(id)
    }
    Ok((tabs, tags))
}
pub(super) fn insert(lib: &mut Library, rows: &[Record], progress: &Progress) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut documents = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        if !progress.record(i)? {
            break;
        }
        let doc = Document::from_plain(r.get("Описание"));
        if !crate::domain::model::has_content(
            normalized_title(Some(r.get("Название"))).as_deref(),
            &doc,
            r.get("Комментарий"),
            0,
        ) {
            return Err(format!("ID {}: полностью пустая заметка", r.get("ID")).into());
        }
        doc.validate()?;
        documents.push((serde_json::to_vec_pretty(&doc)?, doc.plain().into_bytes()));
    }
    progress.record(documents.len())?;
    let keep = progress.finish()?;
    let rows = &rows[..keep];
    let mut catalog = lib.catalog().clone();
    let nums = lib.reserve_numbers(rows.len().try_into()?, |_| {})?;
    let ids = rows
        .iter()
        .map(|r| Ok((r.get("ID").parse::<u64>()?, CardId::new())))
        .collect::<Result<HashMap<_, _>>>()?;
    let mut files = Vec::new();
    let mut expected = HashMap::new();
    let now = Utc::now();
    for (i, (r, (description_json, plain))) in rows.iter().zip(documents).enumerate() {
        let (tabs, tags) = memberships(r, &mut catalog)?;
        let id = ids[&r.get("ID").parse::<u64>()?];
        let manifest = CardManifest {
            version: SCHEMA,
            id,
            number: CardNumber::new(nums.get() + i as u64).unwrap(),
            revision: Revision::first(),
            title: normalized_title(Some(r.get("Название"))),
            dream_at: r.get("Дата").parse()?,
            created_at: now,
            updated_at: now,
            tabs,
            tags,
            outgoing: links(r)?
                .iter()
                .filter_map(|n| ids.get(n).copied())
                .collect(),
            media: vec![],
            cover: None,
        };
        manifest.validate()?;
        manifest.validate_assignments(&catalog)?;
        for (name, bytes) in [
            ("card.json", serde_json::to_vec_pretty(&manifest)?),
            ("description.json", description_json),
            ("description.txt", plain),
            ("note.txt", r.get("Комментарий").as_bytes().to_vec()),
        ] {
            let path = format!("{id}/{name}");
            expected.insert(path.clone(), None);
            files.push(WriteFile { path, bytes });
        }
    }
    // Bump the catalog revision with the batch so reopening after an interruption
    // also detects an index that predates these new cards.
    {
        let path = ".dreamlist/catalog.json";
        let bytes = fs::read(checked_path(lib.root(), path)?)?;
        if serde_json::from_slice::<Catalog>(&bytes)? != *lib.catalog() {
            return Err("Справочник изменён извне".into());
        }
        catalog.revision = catalog.revision.next().ok_or("Исчерпаны ревизии")?;
        catalog.validate()?;
        expected.insert(path.into(), Some(transaction::hash(&bytes)));
        files.push(WriteFile {
            path: path.into(),
            bytes: serde_json::to_vec_pretty(&catalog)?,
        });
    }
    transaction::commit_checked(lib.root(), files, &expected, |_| {})?;
    lib.catalog = catalog;
    if let Err(e) = lib.rebuild_index() {
        lib.index_error = Some(e.to_string());
    }
    Ok(())
}
