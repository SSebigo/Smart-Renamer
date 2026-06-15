use crate::config::RenameEntry;
use chrono::Utc;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;

static DB: std::sync::OnceLock<Mutex<Connection>> = std::sync::OnceLock::new();

fn get_db() -> &'static Mutex<Connection> {
    DB.get_or_init(|| {
        let path = db_path();
        let conn = Connection::open(&path).expect("Failed to open SQLite database");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS renamed_files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                old_path TEXT NOT NULL UNIQUE,
                new_path TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                naming_scheme TEXT NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_old_path ON renamed_files(old_path);",
        )
        .expect("Failed to create SQLite tables");
        Mutex::new(conn)
    })
}

fn db_path() -> PathBuf {
    crate::config::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("smart-renamer.db")
}

pub fn init() {
    let _ = get_db();
}

pub fn add(old_path: &str, new_path: &str, scheme: &str) -> Result<(), String> {
    let db = get_db();
    let conn = db.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO renamed_files (old_path, new_path, timestamp, naming_scheme)
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            old_path,
            new_path,
            Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            scheme
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_all() -> Vec<RenameEntry> {
    let db = get_db();
    let conn = match db.lock() {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut stmt = match conn
        .prepare("SELECT old_path, new_path, timestamp, naming_scheme FROM renamed_files ORDER BY id DESC")
    {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let rows = stmt.query_map([], |row| {
        Ok(RenameEntry {
            old_path: row.get(0)?,
            new_path: row.get(1)?,
            timestamp: row.get(2)?,
            naming_scheme: row.get(3)?,
        })
    });
    match rows {
        Ok(iter) => iter.filter_map(|r| r.ok()).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn clear_all() -> Result<(), String> {
    let db = get_db();
    let conn = db.lock().map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM renamed_files", [])
        .map_err(|e| e.to_string())?;
    Ok(())
}
