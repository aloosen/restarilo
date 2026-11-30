//! Build one snapshot's path index by walking tree IDs with SQLite reuse.

use crate::config::Config;
use crate::restic_cmd::list_snapshots;
use crate::restic_killable::cancel_requested;
use crate::search_index_db::SearchIndexDb;
use crate::search_index_lock::{
    join_until_lock, try_acquire_snapshot_lock, JoinOutcome, SnapshotLockGuard, TryLock,
};
use crate::search_index_store::{
    begin_snapshot_build, get_snapshot_status, insert_entries, mark_snapshot_complete,
    mark_snapshot_failed, IndexEntry, SnapshotIndexStatus,
};
use crate::search_index_walk::walk_tree_entries;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexSnapshotOutcome {
    Complete,
    JoinedComplete,
    Cancelled,
}

enum AcquireBuild {
    Ready(SnapshotLockGuard),
    JoinedComplete,
    Cancelled,
}

#[derive(Deserialize)]
struct LsNode {
    #[serde(default)]
    name: String,
    #[serde(rename = "type")]
    #[serde(default)]
    node_type: String,
    #[serde(default)]
    path: String,
}

pub fn entry_from_ls_line(snapshot_id: &str, line: &str) -> Option<IndexEntry> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let node: LsNode = serde_json::from_str(line).ok()?;
    if node.path.is_empty() {
        return None;
    }
    let name = if node.name.is_empty() {
        node.path.rsplit('/').next()?.to_string()
    } else {
        node.name
    };
    Some(IndexEntry {
        snapshot_id: snapshot_id.to_string(),
        path: node.path,
        name,
        is_dir: node.node_type == "dir",
    })
}

/// Acquire OS lock (or join/takeover), then walk trees into the index.
pub fn index_snapshot(
    cfg: &Config,
    repo_name: &str,
    db: &SearchIndexDb,
    snapshot_id: &str,
    action_id: &str,
    mut progress_cb: impl FnMut(u64),
) -> Result<IndexSnapshotOutcome, String> {
    let guard = match acquire_build_guard(db, snapshot_id, action_id)? {
        AcquireBuild::JoinedComplete => return Ok(IndexSnapshotOutcome::JoinedComplete),
        AcquireBuild::Cancelled => return Ok(IndexSnapshotOutcome::Cancelled),
        AcquireBuild::Ready(g) => g,
    };
    match build_under_lock(cfg, repo_name, db, snapshot_id, action_id, &guard, &mut progress_cb)
    {
        Ok(()) => Ok(IndexSnapshotOutcome::Complete),
        Err(e) if e.starts_with("CANCELLED:") => {
            let _ = abort_partial(db, snapshot_id);
            Ok(IndexSnapshotOutcome::Cancelled)
        }
        Err(e) => {
            let _ = abort_partial(db, snapshot_id);
            Err(e)
        }
    }
}

fn acquire_build_guard(
    db: &SearchIndexDb,
    snapshot_id: &str,
    action_id: &str,
) -> Result<AcquireBuild, String> {
    let locks = db.locks_dir();
    match try_acquire_snapshot_lock(&locks, snapshot_id)? {
        TryLock::Acquired(g) => {
            if get_snapshot_status(db, snapshot_id)? == Some(SnapshotIndexStatus::Complete) {
                Ok(AcquireBuild::JoinedComplete)
            } else {
                Ok(AcquireBuild::Ready(g))
            }
        }
        TryLock::Busy => match join_until_lock(&locks, snapshot_id, db, || {
            cancel_requested(action_id)
        })? {
            JoinOutcome::Complete => Ok(AcquireBuild::JoinedComplete),
            JoinOutcome::Cancelled => Ok(AcquireBuild::Cancelled),
            JoinOutcome::Takeover(g) => Ok(AcquireBuild::Ready(g)),
        },
    }
}

fn tree_id_from_rows(
    rows: &[crate::restic_cmd::SnapshotRow],
    snapshot_id: &str,
) -> Result<String, String> {
    rows.iter()
        .find(|s| {
            s.id == snapshot_id || s.id.starts_with(snapshot_id) || snapshot_id.starts_with(&s.id)
        })
        .map(|s| s.tree.clone())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("snapshot root tree not found for id '{snapshot_id}'"))
}

fn resolve_root_tree_id(cfg: &Config, repo_name: &str, snapshot_id: &str) -> Result<String, String> {
    let rows = list_snapshots(cfg, repo_name)?;
    tree_id_from_rows(&rows, snapshot_id)
}

fn build_under_lock(
    cfg: &Config,
    repo_name: &str,
    db: &SearchIndexDb,
    snapshot_id: &str,
    action_id: &str,
    _guard: &SnapshotLockGuard,
    progress_cb: &mut impl FnMut(u64),
) -> Result<(), String> {
    let root_tree = resolve_root_tree_id(cfg, repo_name, snapshot_id)?;
    begin_snapshot_build(db, snapshot_id)?;
    let mut reported = 0u64;
    let total = walk_tree_entries(
        cfg,
        repo_name,
        db,
        snapshot_id,
        &root_tree,
        &mut || cancel_requested(action_id),
        |batch| {
            insert_entries(db, snapshot_id, batch)?;
            reported += batch.len() as u64;
            progress_cb(reported);
            Ok(())
        },
    )?;
    mark_snapshot_complete(db, snapshot_id)?;
    progress_cb(total);
    Ok(())
}

fn abort_partial(db: &SearchIndexDb, snapshot_id: &str) -> Result<(), String> {
    begin_snapshot_build(db, snapshot_id)?;
    mark_snapshot_failed(db, snapshot_id)
}

#[cfg(test)]
#[path = "search_index_build_tests.rs"]
mod tests;
