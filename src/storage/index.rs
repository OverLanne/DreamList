//! Rebuildable metadata-only SQLite projection. Content never enters SQL.
use super::{
    library::Library,
    transaction::{Result, checked_path},
};
use crate::domain::{
    ids::CardId,
    model::{CardManifest, MediaKind},
};
use rusqlite::{Connection, params};
use std::{
    collections::HashMap,
    fs::{self, File},
};
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub path: String,
    pub reason: String,
}
#[derive(Debug)]
pub struct IndexReport {
    pub indexed: usize,
    pub diagnostics: Vec<Diagnostic>,
}
const SCHEMA: &str = "
PRAGMA user_version=1;
CREATE TABLE cards(id TEXT PRIMARY KEY, number TEXT NOT NULL UNIQUE, relative_path TEXT NOT NULL, revision TEXT NOT NULL, dream_at TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, photos INTEGER NOT NULL, videos INTEGER NOT NULL, deleted INTEGER NOT NULL);
CREATE TABLE tags(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL UNIQUE, color TEXT);
CREATE TABLE tabs(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL UNIQUE, position INTEGER NOT NULL);
CREATE TABLE card_tags(card_id TEXT NOT NULL, tag_id TEXT NOT NULL, PRIMARY KEY(card_id,tag_id));
CREATE TABLE card_tabs(card_id TEXT NOT NULL, tab_id TEXT NOT NULL, PRIMARY KEY(card_id,tab_id));
CREATE TABLE links(source_id TEXT NOT NULL, target_id TEXT NOT NULL, PRIMARY KEY(source_id,target_id));
CREATE TABLE index_state(library_id TEXT NOT NULL, catalog_revision TEXT NOT NULL, dirty INTEGER NOT NULL);
";
impl Library {
    pub fn rebuild_index(&mut self) -> Result<IndexReport> {
        self.ensure_readable()?;
        self.index_error = Some("Индекс требует перестройки".into());
        let target = checked_path(self.root(), ".dreamlist/index.sqlite")?;
        let mut sidecars = vec![];
        for suffix in ["-wal", "-shm", "-journal"] {
            let path = checked_path(self.root(), &format!(".dreamlist/index.sqlite{suffix}"))?;
            if path.exists() {
                sidecars.push((suffix, path));
            }
        }
        let preserve_previous = target.exists()
            && !Connection::open_with_flags(&target, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .ok()
                .is_some_and(|db| {
                    db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))
                        .is_ok_and(|s| s == "ok")
                        && db
                            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                            .is_ok_and(|v| v == 1)
                });
        if target.exists()
            && let Ok(db) =
                Connection::open_with_flags(&target, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            && let Ok(version) = db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            && version > 1
        {
            return Err("Индекс создан более новой версией приложения".into());
        }
        let mut diagnostics = vec![];
        let mut ids = HashMap::new();
        let mut numbers = HashMap::new();
        let mut cards = vec![];
        for prefix in ["", ".dreamlist/trash/"] {
            let folder = if prefix.is_empty() {
                super::layout::notes(self.root())?
            } else {
                checked_path(self.root(), ".dreamlist/trash")?
            };
            if !folder.exists() {
                continue;
            }
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if prefix.is_empty() && (name == ".dreamlist" || name == "library.json") {
                    continue;
                }
                if !entry.file_type()?.is_dir() && !entry.file_type()?.is_symlink() {
                    continue;
                }
                let relative = format!("{prefix}{name}");
                let result = (|| -> Result<CardManifest> {
                    let id: CardId = name.parse()?;
                    let path = checked_path(self.root(), &format!("{relative}/card.json"))?;
                    let mut manifest: CardManifest = serde_json::from_slice(&fs::read(path)?)?;
                    *ids.entry(manifest.id).or_insert(0) += 1;
                    *numbers.entry(manifest.number).or_insert(0) += 1;
                    manifest.validate()?;
                    if manifest.id != id {
                        return Err("ID не совпадает с именем папки".into());
                    }
                    manifest
                        .tags
                        .retain(|id| !self.catalog().deleted_tags.contains(id));
                    manifest
                        .tabs
                        .retain(|id| !self.catalog().deleted_tabs.contains(id));
                    manifest.validate_assignments(self.catalog())?;
                    self.read_card_at(id, &relative)?;
                    Ok(manifest)
                })();
                match result {
                    Ok(card) => cards.push((relative, card, !prefix.is_empty())),
                    Err(error) => diagnostics.push(Diagnostic {
                        path: relative,
                        reason: error.to_string(),
                    }),
                }
            }
        }
        cards.retain(|(path, card, _)| {
            let valid = ids[&card.id] == 1 && numbers[&card.number] == 1;
            if !valid {
                diagnostics.push(Diagnostic {
                    path: path.clone(),
                    reason: "Повтор ID или номера; запись исключена из индекса".into(),
                });
            }
            valid
        });
        let temporary = checked_path(
            self.root(),
            &format!(".dreamlist/index-build-{}.sqlite", uuid::Uuid::new_v4()),
        )?;
        let build = (|| -> Result<()> {
            let mut db = Connection::open(&temporary)?;
            db.execute_batch(SCHEMA)?;
            let tx = db.transaction()?;
            tx.execute(
                "INSERT INTO index_state VALUES (?1,?2,0)",
                params![
                    self.manifest().id.to_string(),
                    self.catalog().revision.get().to_string()
                ],
            )?;
            for tag in &self.catalog().tags {
                tx.execute(
                    "INSERT INTO tags VALUES (?1,?2,?3,?4)",
                    params![
                        tag.id.to_string(),
                        tag.name,
                        tag.key,
                        tag.color
                            .map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                    ],
                )?;
            }
            for (position, tab) in self.catalog().tabs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO tabs VALUES (?1,?2,?3,?4)",
                    params![tab.id.to_string(), tab.name, tab.key, position as i64],
                )?;
            }
            for (path, card, deleted) in &cards {
                insert_card(&tx, path, card, *deleted)?;
            }
            tx.commit()?;
            db.close().map_err(|(_, error)| error)?;
            File::open(&temporary)?.sync_all()?;
            if target.exists() && (preserve_previous || !sidecars.is_empty()) {
                let backup = checked_path(
                    self.root(),
                    &format!(".dreamlist/index-damaged-{}.sqlite", uuid::Uuid::new_v4()),
                )?;
                fs::hard_link(&target, &backup)?;
            }
            for (suffix, path) in &sidecars {
                let backup = checked_path(
                    self.root(),
                    &format!(
                        ".dreamlist/index-damaged-{}.sqlite{suffix}",
                        uuid::Uuid::new_v4()
                    ),
                )?;
                fs::rename(path, backup)?;
            }
            fs::rename(&temporary, &target)?;
            File::open(target.parent().unwrap())?.sync_all()?;
            Ok(())
        })();
        if build.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        build?;
        diagnostics.sort_by(|a, b| a.path.cmp(&b.path));
        self.index_error = None;
        self.diagnostics.clone_from(&diagnostics);
        Ok(IndexReport {
            indexed: cards.len(),
            diagnostics,
        })
    }
}
fn insert_card(db: &Connection, path: &str, card: &CardManifest, deleted: bool) -> Result<()> {
    db.execute(
        "INSERT INTO cards VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            card.id.to_string(),
            format!("{:020}", card.number.get()),
            path,
            card.revision.get().to_string(),
            card.dream_at.to_rfc3339(),
            card.created_at.to_rfc3339(),
            card.updated_at.to_rfc3339(),
            card.media
                .iter()
                .filter(|m| m.kind == MediaKind::Photo)
                .count() as i64,
            card.media
                .iter()
                .filter(|m| m.kind == MediaKind::Video)
                .count() as i64,
            deleted
        ],
    )?;
    for id in &card.tags {
        db.execute(
            "INSERT INTO card_tags VALUES (?1,?2)",
            params![card.id.to_string(), id.to_string()],
        )?;
    }
    for id in &card.tabs {
        db.execute(
            "INSERT INTO card_tabs VALUES (?1,?2)",
            params![card.id.to_string(), id.to_string()],
        )?;
    }
    for id in &card.outgoing {
        db.execute(
            "INSERT INTO links VALUES (?1,?2)",
            params![card.id.to_string(), id.to_string()],
        )?;
    }
    Ok(())
}

impl Library {
    /// Update a committed card without storing its title, description or note.
    pub(super) fn index_saved_card(&mut self, card: &CardManifest) -> Result<()> {
        let path = checked_path(self.root(), ".dreamlist/index.sqlite")?;
        if !path.exists() || self.index_error.is_some() {
            self.rebuild_index()?;
            return Ok(());
        }
        let mut db =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let version: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != 1 {
            return Err("Неподдерживаемая версия индекса".into());
        }
        let library: String =
            db.query_row("SELECT library_id FROM index_state", [], |r| r.get(0))?;
        if library != self.manifest().id.to_string() {
            return Err("Индекс другой библиотеки".into());
        }
        db.execute("UPDATE index_state SET dirty=1", [])?;
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM card_tags WHERE card_id=?1",
            [card.id.to_string()],
        )?;
        tx.execute(
            "DELETE FROM card_tabs WHERE card_id=?1",
            [card.id.to_string()],
        )?;
        tx.execute(
            "DELETE FROM links WHERE source_id=?1",
            [card.id.to_string()],
        )?;
        tx.execute("DELETE FROM cards WHERE id=?1", [card.id.to_string()])?;
        tx.execute("DELETE FROM tags", [])?;
        tx.execute("DELETE FROM tabs", [])?;
        for tag in &self.catalog().tags {
            tx.execute(
                "INSERT INTO tags VALUES (?1,?2,?3,?4)",
                params![
                    tag.id.to_string(),
                    tag.name,
                    tag.key,
                    tag.color
                        .map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                ],
            )?;
        }
        for (position, tab) in self.catalog().tabs.iter().enumerate() {
            tx.execute(
                "INSERT INTO tabs VALUES (?1,?2,?3,?4)",
                params![tab.id.to_string(), tab.name, tab.key, position as i64],
            )?;
        }
        insert_card(&tx, &card.id.to_string(), card, false)?;
        tx.execute(
            "UPDATE index_state SET catalog_revision=?1,dirty=0",
            [self.catalog().revision.get().to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }
}

impl Library {
    pub fn indexed_card_ids(&self) -> Result<Vec<CardId>> {
        self.ensure_readable()?;
        let path = checked_path(self.root(), ".dreamlist/index.sqlite")?;
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let (library, dirty): (String, bool) =
            db.query_row("SELECT library_id,dirty FROM index_state", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        if library != self.manifest().id.to_string() || dirty || self.index_error.is_some() {
            return Err("Индекс недоступен или требует перестройки".into());
        }
        let mut query = db.prepare("SELECT id FROM cards WHERE deleted=0 ORDER BY number DESC")?;
        let rows = query.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|row| Ok(row?.parse()?)).collect()
    }
}

impl Library {
    pub(super) fn cached_index_usable(&self) -> Result<bool> {
        for suffix in ["-wal", "-shm", "-journal"] {
            if checked_path(self.root(), &format!(".dreamlist/index.sqlite{suffix}"))?.exists() {
                return Ok(false);
            }
        }
        let path = checked_path(self.root(), ".dreamlist/index.sqlite")?;
        if !path.exists() {
            return Ok(false);
        }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: u32 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != 1 {
            return Ok(false);
        }
        let check: String = db.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if check != "ok" {
            return Ok(false);
        }
        let (library, revision, dirty): (String, String, bool) = db.query_row(
            "SELECT library_id,catalog_revision,dirty FROM index_state",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(library == self.manifest().id.to_string()
            && revision == self.catalog().revision.get().to_string()
            && !dirty)
    }
}
