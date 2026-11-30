//! Build one snapshot's path index via streaming `restic ls --json --recursive`.

use crate::config::Config;
use crate::restic_killable::cancel_requested;
use crate::restic_killable_stream::run_restic_killable_stream;
use crate::search_index_db::SearchIndexDb;
use crate::search_index_lock::{
    join_until_lock, try_acquire_snapshot_lock, JoinOutcome, SnapshotLockGuard, TryLock,
};
use crate::search_index_store::{
    begin_snapshot_build, get_snapshot_status, insert_entries, mark_snapshot_complete,
    mark_snapshot_failed, IndexEntry, SnapshotIndexStatus,
};
use serde::Deserialize;

const BATCH: usize = 256;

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

/// Acquire OS lock (or join/takeover), then stream `ls` into the index.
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

fn build_under_lock(
    cfg: &Config,
    repo_name: &str,
    db: &SearchIndexDb,
    snapshot_id: &str,
    action_id: &str,
    _guard: &SnapshotLockGuard,
    progress_cb: &mut impl FnMut(u64),
) -> Result<(), String> {
    begin_snapshot_build(db, snapshot_id)?;
    let mut batch = Vec::with_capacity(BATCH);
    let mut total = 0u64;
    let snap = snapshot_id.to_string();
    let result = run_restic_killable_stream(
        cfg,
        repo_name,
        &["ls", snapshot_id, "--json", "--recursive"],
        action_id,
        |line| {
            if let Some(entry) = entry_from_ls_line(&snap, line) {
                batch.push(entry);
                if batch.len() >= BATCH {
                    flush_batch(db, &snap, &mut batch, &mut total, progress_cb)?;
                }
            }
            Ok(())
        },
    );
    if !batch.is_empty() {
        flush_batch(db, &snap, &mut batch, &mut total, progress_cb)?;
    }
    result?;
    mark_snapshot_complete(db, snapshot_id)?;
    progress_cb(total);
    Ok(())
}

fn flush_batch(
    db: &SearchIndexDb,
    snapshot_id: &str,
    batch: &mut Vec<IndexEntry>,
    total: &mut u64,
    progress_cb: &mut impl FnMut(u64),
) -> Result<(), String> {
    insert_entries(db, snapshot_id, batch)?;
    *total += batch.len() as u64;
    batch.clear();
    progress_cb(*total);
    Ok(())
}

fn abort_partial(db: &SearchIndexDb, snapshot_id: &str) -> Result<(), String> {
    begin_snapshot_build(db, snapshot_id)?;
    mark_snapshot_failed(db, snapshot_id)
}

#[cfg(test)]
#[path = "search_index_build_tests.rs"]
mod tests;
