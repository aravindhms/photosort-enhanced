use crate::config::{SortConfig, SortPreset};
use crate::error::{PhotoSortError, Result};
use chrono::Utc;
use directories::ProjectDirs;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Completed,
    CompletedWithErrors,
    Cancelled,
    Undone,
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::CompletedWithErrors => "completed_with_errors",
            Self::Cancelled => "cancelled",
            Self::Undone => "undone",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "completed" => Self::Completed,
            "completed_with_errors" => Self::CompletedWithErrors,
            "cancelled" => Self::Cancelled,
            "undone" => Self::Undone,
            _ => Self::Running,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ItemAction {
    Copied,
    Moved,
    Quarantined,
    Overwritten,
}

impl ItemAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Copied => "copied",
            Self::Moved => "moved",
            Self::Quarantined => "quarantined",
            Self::Overwritten => "overwritten",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "moved" => Self::Moved,
            "quarantined" => Self::Quarantined,
            "overwritten" => Self::Overwritten,
            _ => Self::Copied,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSummary {
    pub id: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: RunStatus,
    pub source_dir: String,
    pub destination_dir: String,
    pub process_mode: String,
    pub folder_structure: String,
    pub total_files: usize,
    pub processed_files: usize,
    pub skipped_files: usize,
    pub error_files: usize,
    pub bytes_processed: u64,
    pub undoable_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunItemRecord {
    pub id: i64,
    pub run_id: String,
    pub original_path: String,
    pub new_path: String,
    pub action: ItemAction,
    pub status: String,
    pub blake3_hash: String,
    pub bytes: u64,
    pub created_at: String,
}

#[derive(Clone)]
pub struct HistoryStore {
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl HistoryStore {
    pub fn default_db_path() -> Result<PathBuf> {
        if let Ok(custom) = std::env::var("PHOTOSORT_HISTORY_DB") {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }

        let proj = ProjectDirs::from("com", "aravindhms", "PhotoSort").ok_or_else(|| {
            PhotoSortError::InvalidConfig("Could not resolve OS application data directory".into())
        })?;
        Ok(proj.data_local_dir().join("history.db"))
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::default_db_path()?;
        Self::open(&path)
    }

    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS runs (
                id TEXT PRIMARY KEY,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                status TEXT NOT NULL,
                source_dir TEXT NOT NULL,
                destination_dir TEXT NOT NULL,
                process_mode TEXT NOT NULL,
                folder_structure TEXT NOT NULL,
                total_files INTEGER NOT NULL DEFAULT 0,
                processed_files INTEGER NOT NULL DEFAULT 0,
                skipped_files INTEGER NOT NULL DEFAULT 0,
                error_files INTEGER NOT NULL DEFAULT 0,
                bytes_processed INTEGER NOT NULL DEFAULT 0,
                config_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS run_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
                original_path TEXT NOT NULL,
                new_path TEXT NOT NULL,
                action TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'applied',
                blake3_hash TEXT NOT NULL,
                bytes INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_run_items_run_id ON run_items(run_id);

            CREATE TABLE IF NOT EXISTS presets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                description TEXT NOT NULL DEFAULT '',
                config_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            ",
        )?;

        Ok(Self {
            db_path: db_path.to_path_buf(),
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn create_run(&self, config: &SortConfig, total_files: usize) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let started_at = Utc::now().to_rfc3339();
        let config_json = serde_json::to_string(config)?;
        let process_mode = format!("{:?}", config.process_mode).to_lowercase();
        let folder_structure = config.folder_structure.label();

        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute(
            "INSERT INTO runs (
                id, started_at, status, source_dir, destination_dir,
                process_mode, folder_structure, total_files, config_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                started_at,
                RunStatus::Running.as_str(),
                config.source_dir.to_string_lossy().to_string(),
                config.destination_dir.to_string_lossy().to_string(),
                process_mode,
                folder_structure,
                total_files as i64,
                config_json
            ],
        )?;

        Ok(id)
    }

    pub fn record_item(
        &self,
        run_id: &str,
        original_path: &Path,
        new_path: &Path,
        action: ItemAction,
        blake3_hash: &str,
        bytes: u64,
    ) -> Result<()> {
        let created_at = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute(
            "INSERT INTO run_items (
                run_id, original_path, new_path, action, status, blake3_hash, bytes, created_at
            ) VALUES (?1, ?2, ?3, ?4, 'applied', ?5, ?6, ?7)",
            params![
                run_id,
                original_path.to_string_lossy().to_string(),
                new_path.to_string_lossy().to_string(),
                action.as_str(),
                blake3_hash,
                bytes as i64,
                created_at
            ],
        )?;
        Ok(())
    }

    pub fn finish_run(
        &self,
        run_id: &str,
        status: RunStatus,
        processed: usize,
        skipped: usize,
        errors: usize,
        bytes_processed: u64,
    ) -> Result<()> {
        let finished_at = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute(
            "UPDATE runs
             SET finished_at = ?1, status = ?2, processed_files = ?3,
                 skipped_files = ?4, error_files = ?5, bytes_processed = ?6
             WHERE id = ?7",
            params![
                finished_at,
                status.as_str(),
                processed as i64,
                skipped as i64,
                errors as i64,
                bytes_processed as i64,
                run_id
            ],
        )?;
        Ok(())
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<RunSummary>> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT r.id, r.started_at, r.finished_at, r.status, r.source_dir, r.destination_dir,
                    r.process_mode, r.folder_structure, r.total_files, r.processed_files,
                    r.skipped_files, r.error_files, r.bytes_processed,
                    (SELECT COUNT(*) FROM run_items ri WHERE ri.run_id = r.id AND ri.status = 'applied') AS undoable_count
             FROM runs r
             ORDER BY r.started_at DESC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(RunSummary {
                id: row.get(0)?,
                started_at: row.get(1)?,
                finished_at: row.get(2)?,
                status: RunStatus::from_str(&row.get::<_, String>(3)?),
                source_dir: row.get(4)?,
                destination_dir: row.get(5)?,
                process_mode: row.get(6)?,
                folder_structure: row.get(7)?,
                total_files: row.get::<_, i64>(8)? as usize,
                processed_files: row.get::<_, i64>(9)? as usize,
                skipped_files: row.get::<_, i64>(10)? as usize,
                error_files: row.get::<_, i64>(11)? as usize,
                bytes_processed: row.get::<_, i64>(12)? as u64,
                undoable_count: row.get::<_, i64>(13)? as usize,
            })
        })?;

        let mut runs = Vec::new();
        for r in rows {
            runs.push(r?);
        }
        Ok(runs)
    }

    pub fn get_run(&self, run_id: &str) -> Result<RunSummary> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        let run = conn
            .query_row(
                "SELECT r.id, r.started_at, r.finished_at, r.status, r.source_dir, r.destination_dir,
                        r.process_mode, r.folder_structure, r.total_files, r.processed_files,
                        r.skipped_files, r.error_files, r.bytes_processed,
                        (SELECT COUNT(*) FROM run_items ri WHERE ri.run_id = r.id AND ri.status = 'applied') AS undoable_count
                 FROM runs r
                 WHERE r.id = ?1",
                params![run_id],
                |row| {
                    Ok(RunSummary {
                        id: row.get(0)?,
                        started_at: row.get(1)?,
                        finished_at: row.get(2)?,
                        status: RunStatus::from_str(&row.get::<_, String>(3)?),
                        source_dir: row.get(4)?,
                        destination_dir: row.get(5)?,
                        process_mode: row.get(6)?,
                        folder_structure: row.get(7)?,
                        total_files: row.get::<_, i64>(8)? as usize,
                        processed_files: row.get::<_, i64>(9)? as usize,
                        skipped_files: row.get::<_, i64>(10)? as usize,
                        error_files: row.get::<_, i64>(11)? as usize,
                        bytes_processed: row.get::<_, i64>(12)? as u64,
                        undoable_count: row.get::<_, i64>(13)? as usize,
                    })
                },
            )
            .optional()?;

        run.ok_or_else(|| PhotoSortError::RunNotFound(run_id.to_string()))
    }

    pub fn get_latest_undoable_run_id(&self) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        let id = conn
            .query_row(
                "SELECT r.id
                 FROM runs r
                 WHERE EXISTS (
                     SELECT 1 FROM run_items ri WHERE ri.run_id = r.id AND ri.status = 'applied'
                 )
                 ORDER BY r.started_at DESC
                 LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(id)
    }

    pub fn get_run_items(&self, run_id: &str) -> Result<Vec<RunItemRecord>> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, run_id, original_path, new_path, action, status, blake3_hash, bytes, created_at
             FROM run_items
             WHERE run_id = ?1
             ORDER BY id DESC",
        )?;

        let rows = stmt.query_map(params![run_id], |row| {
            Ok(RunItemRecord {
                id: row.get(0)?,
                run_id: row.get(1)?,
                original_path: row.get(2)?,
                new_path: row.get(3)?,
                action: ItemAction::from_str(&row.get::<_, String>(4)?),
                status: row.get(5)?,
                blake3_hash: row.get(6)?,
                bytes: row.get::<_, i64>(7)? as u64,
                created_at: row.get(8)?,
            })
        })?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    }

    pub fn mark_item_undone(&self, item_id: i64, status: &str) -> Result<()> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute(
            "UPDATE run_items SET status = ?1 WHERE id = ?2",
            params![status, item_id],
        )?;
        Ok(())
    }

    pub fn mark_run_undone(&self, run_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute(
            "UPDATE runs SET status = ?1 WHERE id = ?2",
            params![RunStatus::Undone.as_str(), run_id],
        )?;
        Ok(())
    }

    pub fn delete_run(&self, run_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute("DELETE FROM runs WHERE id = ?1", params![run_id])?;
        Ok(())
    }

    pub fn save_preset(
        &self,
        name: &str,
        description: &str,
        config: &SortConfig,
    ) -> Result<SortPreset> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(PhotoSortError::InvalidConfig(
                "Preset name cannot be empty".into(),
            ));
        }

        let updated_at = Utc::now().to_rfc3339();
        let config_json = serde_json::to_string(config)?;
        let conn = self.conn.lock().expect("history mutex poisoned");

        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM presets WHERE name = ?1",
                params![trimmed],
                |row| row.get(0),
            )
            .optional()?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        conn.execute(
            "INSERT INTO presets (id, name, description, config_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                config_json = excluded.config_json,
                updated_at = excluded.updated_at",
            params![id, trimmed, description.trim(), config_json, updated_at],
        )?;

        Ok(SortPreset {
            id,
            name: trimmed.to_string(),
            description: description.trim().to_string(),
            config: config.clone(),
            updated_at,
        })
    }

    pub fn list_presets(&self) -> Result<Vec<SortPreset>> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, description, config_json, updated_at
             FROM presets
             ORDER BY updated_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let name: String = row.get(1)?;
            let description: String = row.get(2)?;
            let config_json: String = row.get(3)?;
            let updated_at: String = row.get(4)?;
            Ok((id, name, description, config_json, updated_at))
        })?;

        let mut presets = Vec::new();
        for row in rows {
            let (id, name, description, config_json, updated_at) = row?;
            if let Ok(config) = serde_json::from_str::<SortConfig>(&config_json) {
                presets.push(SortPreset {
                    id,
                    name,
                    description,
                    config,
                    updated_at,
                });
            }
        }
        Ok(presets)
    }

    pub fn delete_preset(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("history mutex poisoned");
        conn.execute("DELETE FROM presets WHERE id = ?1", params![id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn history_and_presets_crud_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let store = HistoryStore::open(&tmp.path().join("history.db")).unwrap();

        let mut cfg = SortConfig::default();
        cfg.source_dir = PathBuf::from("/src");
        cfg.destination_dir = PathBuf::from("/dest");
        cfg.custom_prefix = "Test".into();

        // Preset save + upsert + delete
        let p1 = store.save_preset("Camera", "SD import", &cfg).unwrap();
        let p2 = store.save_preset("Camera", "Updated desc", &cfg).unwrap();
        assert_eq!(p1.id, p2.id);
        assert_eq!(store.list_presets().unwrap().len(), 1);
        store.delete_preset(&p1.id).unwrap();
        assert!(store.list_presets().unwrap().is_empty());

        // Run + item lifecycle
        let run_id = store.create_run(&cfg, 2).unwrap();
        store
            .record_item(
                &run_id,
                Path::new("/src/a.jpg"),
                Path::new("/dest/a.jpg"),
                ItemAction::Copied,
                "abc123",
                1024,
            )
            .unwrap();
        store
            .finish_run(&run_id, RunStatus::Completed, 1, 1, 0, 1024)
            .unwrap();

        assert_eq!(
            store.get_latest_undoable_run_id().unwrap().as_deref(),
            Some(run_id.as_str())
        );
        assert_eq!(store.get_run_items(&run_id).unwrap().len(), 1);

        store.delete_run(&run_id).unwrap();
        assert!(matches!(
            store.get_run(&run_id),
            Err(PhotoSortError::RunNotFound(_))
        ));
    }
}
