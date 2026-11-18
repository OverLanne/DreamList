//! Global settings live outside the user-selected library.
use super::transaction::{Result, checked_path};
use rusqlite::{Connection, params};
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
        let home = std::env::var_os("HOME").ok_or("Не удалось найти домашнюю папку")?;
        Ok(PathBuf::from(home).join("Library/Application Support/DreamList"))
    }
    pub fn open(directory: &Path) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let root = fs::canonicalize(directory)?;
        let path = checked_path(&root, "settings.sqlite")?;
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        let version: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            0 => {
                let objects: u32 = db.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if objects != 0 {
                    return Err(
                        "Неизвестная структура настроек; файл сохранён без изменений".into(),
                    );
                }
                let tx = db.transaction()?;
                tx.execute_batch("CREATE TABLE settings(singleton INTEGER PRIMARY KEY CHECK(singleton=1), library_path TEXT, reduce_motion INTEGER NOT NULL CHECK(reduce_motion IN (0,1))); INSERT INTO settings VALUES(1,NULL,0); PRAGMA user_version=1;")?;
                tx.commit()?;
            }
            1 => {}
            _ => return Err("Настройки созданы более новой версией приложения".into()),
        }
        Ok(Self { db })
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
    let mut store = SettingsStore::open(directory)?;
    let mut settings = store.load()?;
    settings.reduce_motion = reduce_motion;
    store.save(&settings)?;
    Ok(reduce_motion)
}
