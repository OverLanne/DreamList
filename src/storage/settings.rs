//! Global settings live outside the user-selected library.
use super::transaction::{Result, checked_path};
use crate::{domain::ids::TabId, ui::card_layout::ViewMode};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub library_path: Option<PathBuf>,
    pub reduce_motion: bool,
}
pub struct SettingsStore {
    db: Connection,
}
impl SettingsStore {
    pub fn application_support_path() -> Result<PathBuf> {
        if let Some(directory) =
            std::env::var_os("DREAMLIST_SETTINGS_DIR").filter(|p| !p.is_empty())
        {
            return Ok(PathBuf::from(directory));
        }
        let home = std::env::var_os("HOME").ok_or("Не удалось найти домашнюю папку")?;
        Ok(PathBuf::from(home).join("Library/Application Support/DreamList"))
    }
    pub fn open(directory: &Path) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let root = fs::canonicalize(directory)?;
        let path = checked_path(&root, "settings.sqlite")?;
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: u32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            0 => {
                let objects: u32 = tx.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if objects != 0 {
                    return Err(
                        "Неизвестная структура настроек; файл сохранён без изменений".into(),
                    );
                }
                tx.execute_batch("CREATE TABLE settings(singleton INTEGER PRIMARY KEY CHECK(singleton=1), library_path TEXT, reduce_motion INTEGER NOT NULL CHECK(reduce_motion IN (0,1))); INSERT INTO settings VALUES(1,NULL,0); PRAGMA user_version=1;")?;
            }
            1 => {}
            _ => return Err("Настройки созданы более новой версией приложения".into()),
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS selected_tabs(library_path TEXT PRIMARY KEY, notes_tab TEXT, cinema_category TEXT)")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS cinema_view(library_path TEXT PRIMARY KEY, rail_hidden INTEGER NOT NULL CHECK(rail_hidden IN (0,1)))")?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS view_modes(
                singleton INTEGER PRIMARY KEY CHECK(singleton=1),
                notes TEXT NOT NULL,
                cinema TEXT NOT NULL
            )",
        )?;
        tx.commit()?;
        Ok(Self { db })
    }
    /// Global display modes in (notes, cinema) order, independent of the library path.
    pub fn view_modes(&self) -> Result<(ViewMode, ViewMode)> {
        fn decode(value: &str) -> ViewMode {
            match value {
                "compact" => ViewMode::Compact,
                "list" => ViewMode::List,
                _ => ViewMode::Cards,
            }
        }
        Ok(self
            .db
            .query_row(
                "SELECT notes, cinema FROM view_modes WHERE singleton=1",
                [],
                |row| {
                    Ok((
                        decode(&row.get::<_, String>(0)?),
                        decode(&row.get::<_, String>(1)?),
                    ))
                },
            )
            .optional()?
            .unwrap_or_default())
    }

    pub fn save_view_modes(directory: &Path, notes: ViewMode, cinema: ViewMode) -> Result<()> {
        fn encode(mode: ViewMode) -> &'static str {
            match mode {
                ViewMode::Cards => "cards",
                ViewMode::Compact => "compact",
                ViewMode::List => "list",
            }
        }
        Self::open(directory)?.db.execute(
            "INSERT INTO view_modes(singleton, notes, cinema) VALUES (1,?1,?2)
             ON CONFLICT(singleton) DO UPDATE SET notes=excluded.notes, cinema=excluded.cinema",
            [encode(notes), encode(cinema)],
        )?;
        Ok(())
    }

    pub fn cinema_rail_hidden(&self, library: &Path) -> Result<bool> {
        let key = library
            .to_str()
            .ok_or("Путь библиотеки не является UTF-8")?;
        Ok(self
            .db
            .query_row(
                "SELECT rail_hidden FROM cinema_view WHERE library_path=?1",
                [key],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }
    pub fn save_cinema_rail_hidden(directory: &Path, library: &Path, hidden: bool) -> Result<()> {
        // The schema was initialized when restoring the library. Do not repeat
        // migrations or wait for a competing writer on the UI thread.
        let path = checked_path(&fs::canonicalize(directory)?, "settings.sqlite")?;
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(std::time::Duration::ZERO)?;
        let key = library
            .to_str()
            .ok_or("Путь библиотеки не является UTF-8")?;
        db.execute(
            "INSERT INTO cinema_view(library_path, rail_hidden) VALUES (?1,?2)
            ON CONFLICT(library_path) DO UPDATE SET rail_hidden=excluded.rail_hidden",
            params![key, hidden],
        )?;
        Ok(())
    }
    pub fn selected_tabs(&self, library: &Path) -> Result<(Option<TabId>, Option<String>)> {
        let key = library
            .to_str()
            .ok_or("Путь библиотеки не является UTF-8")?;
        let (tab, category): (Option<String>, Option<String>) = self
            .db
            .query_row(
                "SELECT notes_tab, cinema_category FROM selected_tabs WHERE library_path=?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .unwrap_or_default();
        Ok((tab.map(|s| s.parse()).transpose()?, category))
    }
    pub fn save_selected_tabs(
        &self,
        library: &Path,
        notes: Option<TabId>,
        cinema: Option<&str>,
    ) -> Result<()> {
        let key = library
            .to_str()
            .ok_or("Путь библиотеки не является UTF-8")?;
        self.db.execute("INSERT INTO selected_tabs(library_path,notes_tab,cinema_category) VALUES (?1,?2,?3)
            ON CONFLICT(library_path) DO UPDATE SET notes_tab=excluded.notes_tab, cinema_category=excluded.cinema_category",
            params![key,notes.map(|id| id.to_string()),cinema])?;
        Ok(())
    }
    pub fn light_theme(&self) -> Result<bool> {
        let exists: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='appearance')",
            [],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(false);
        }
        Ok(self
            .db
            .query_row("SELECT light FROM appearance WHERE singleton=1", [], |r| {
                r.get(0)
            })?)
    }
    pub fn save_light_theme(&mut self, light: bool) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS appearance(singleton INTEGER PRIMARY KEY CHECK(singleton=1), light INTEGER NOT NULL CHECK(light IN (0,1)));")?;
        tx.execute("INSERT INTO appearance VALUES (1,?1) ON CONFLICT(singleton) DO UPDATE SET light=excluded.light", [light])?;
        tx.commit()?;
        Ok(())
    }
    pub fn load(&self) -> Result<Settings> {
        Ok(self.db.query_row(
            "SELECT library_path,reduce_motion FROM settings WHERE singleton=1",
            [],
            |row| {
                Ok(Settings {
                    library_path: row.get::<_, Option<String>>(0)?.map(PathBuf::from),
                    reduce_motion: row.get(1)?,
                })
            },
        )?)
    }
    pub fn save(&mut self, settings: &Settings) -> Result<()> {
        let path = settings
            .library_path
            .as_ref()
            .map(|p| {
                if !p.is_absolute() {
                    return Err("Путь библиотеки должен быть абсолютным");
                }
                p.to_str().ok_or("Путь библиотеки не является UTF-8")
            })
            .transpose()?;
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE settings SET library_path=?1,reduce_motion=?2 WHERE singleton=1",
            params![path, settings.reduce_motion],
        )?;
        tx.commit()?;
        Ok(())
    }
}

/// Change the preference while retaining even an unavailable configured library path.
pub fn save_motion(directory: &Path, reduce_motion: bool) -> Result<bool> {
    let store = SettingsStore::open(directory)?;
    store.db.execute(
        "UPDATE settings SET reduce_motion=?1 WHERE singleton=1",
        [reduce_motion],
    )?;
    Ok(reduce_motion)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cinema_view_lock_does_not_block_or_overwrite_other_libraries() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path()).unwrap();
        let a = Path::new("a");
        let b = Path::new("b");
        SettingsStore::save_cinema_rail_hidden(dir.path(), a, true).unwrap();
        store.db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let start = std::time::Instant::now();
        assert!(SettingsStore::save_cinema_rail_hidden(dir.path(), a, false).is_err());
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
        store.db.execute_batch("ROLLBACK").unwrap();
        assert!(store.cinema_rail_hidden(a).unwrap());
        assert!(!store.cinema_rail_hidden(b).unwrap());
    }
}
