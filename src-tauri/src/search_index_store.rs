//! Snapshot entry CRUD against the shared search index.

use crate::search_index_db::SearchIndexDb;
use rusqlite::{params, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

pub use crate::search_index_query::{query_complete, query_provisional};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub snapshot_id: String,
    pub path: String,
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotIndexStatus {
    Pending,
    Building,
    Complete,
    Failed,
}

impl SnapshotIndexStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Building => "building",
            Self::Complete => "complete",
            Self::Failed => "failed",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "building" => Some(Self::Building),
            "complete" => Some(Self::Complete),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

pub fn begin_snapshot_build(db: &SearchIndexDb, snapshot_id: &str) -> Result<(), String> {
    let now = now_secs();
    db.connection()
        .execute(
            "INSERT INTO snapshots(snapshot_id, status, updated_at, entries_count) \
             VALUES (?1, ?2, ?3, 0) ON CONFLICT(snapshot_id) DO UPDATE SET \
             status = excluded.status, updated_at = excluded.updated_at, entries_count = 0",
            params![snapshot_id, SnapshotIndexStatus::Building.as_str(), now],
        )
        .map_err(|e| e.to_string())?;
    db.connection()
        .execute("DELETE FROM entries WHERE snapshot_id = ?1", params![snapshot_id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn insert_entries(
    db: &SearchIndexDb,
    snapshot_id: &str,
    entries: &[IndexEntry],
) -> Result<(), String> {
    let tx = db.connection().unchecked_transaction().map_err(|e| e.to_string())?;
    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO entries(snapshot_id, path, name, is_dir) VALUES (?1, ?2, ?3, ?4)",
            )
            .map_err(|e| e.to_string())?;
        for e in entries {
            stmt.execute(params![snapshot_id, e.path, e.name, i64::from(e.is_dir)])
                .map_err(|err| err.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    let count: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE snapshot_id = ?1",
            params![snapshot_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    db.connection()
        .execute(
            "UPDATE snapshots SET entries_count = ?1, updated_at = ?2 WHERE snapshot_id = ?3",
            params![count, now_secs(), snapshot_id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn mark_snapshot_complete(db: &SearchIndexDb, snapshot_id: &str) -> Result<(), String> {
    set_status(db, snapshot_id, SnapshotIndexStatus::Complete)
}

pub fn mark_snapshot_failed(db: &SearchIndexDb, snapshot_id: &str) -> Result<(), String> {
    set_status(db, snapshot_id, SnapshotIndexStatus::Failed)
}

pub fn get_snapshot_status(
    db: &SearchIndexDb,
    snapshot_id: &str,
) -> Result<Option<SnapshotIndexStatus>, String> {
    let status: Option<String> = db
        .connection()
        .query_row(
            "SELECT status FROM snapshots WHERE snapshot_id = ?1",
            params![snapshot_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(status.as_deref().and_then(SnapshotIndexStatus::parse))
}

fn set_status(
    db: &SearchIndexDb,
    snapshot_id: &str,
    status: SnapshotIndexStatus,
) -> Result<(), String> {
    db.connection()
        .execute(
            "INSERT INTO snapshots(snapshot_id, status, updated_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT(snapshot_id) DO UPDATE SET status = excluded.status, \
             updated_at = excluded.updated_at",
            params![snapshot_id, status.as_str(), now_secs()],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn now_secs() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

#[cfg(test)]
#[path = "search_index_store_tests.rs"]
mod tests;
