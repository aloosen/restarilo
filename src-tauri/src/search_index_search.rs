use crate::config::{resolve_search_index_dir, Config};
use crate::restic_find::FindMatch;
use crate::restic_killable::{ensure_slot, rearm_pending, release_action};
use crate::restic_tree::restic_repository_id;
use crate::search_index_build::{index_snapshot, IndexSnapshotOutcome};
use crate::search_index_db::SearchIndexDb;
use crate::search_index_emit::{
    cap_matches, emit_progress, emit_progress_build_throttled, BuildEmitThrottle,
    SearchIndexProgress,
};
use crate::search_index_store::{
    get_snapshot_status, query_complete, query_provisional, IndexEntry, SnapshotIndexStatus,
};
use tauri::AppHandle;

pub struct IndexedSearchResult {
    pub matches: Vec<FindMatch>,
    pub partial: bool,
    pub truncated: bool,
}

pub fn search_indexed(
    app: &AppHandle,
    cfg: &Config,
    repo_name: &str,
    query: &str,
    snapshot_ids: &[String],
    scope: &str,
    action_id: Option<String>,
) -> Result<IndexedSearchResult, String> {
    let id = ensure_slot(action_id)?;
    let result = run_indexed(app, cfg, repo_name, query, snapshot_ids, scope, &id);
    release_action(&id);
    result
}

fn run_indexed(
    app: &AppHandle,
    cfg: &Config,
    repo_name: &str,
    query: &str,
    snapshot_ids: &[String],
    scope: &str,
    id: &str,
) -> Result<IndexedSearchResult, String> {
    let Some(index_dir) = resolve_search_index_dir(cfg)? else {
        return Err("search_index_dir unset".into());
    };
    let repo_id = restic_repository_id(cfg, repo_name)?;
    let db = SearchIndexDb::open(&index_dir, &repo_id)?;
    let total = snapshot_ids.len() as u32;
    let mut done = 0u32;
    let mut entries_indexed = 0u64;
    let mut build_throttle = BuildEmitThrottle::default();

    emit_phase(
        app, id, repo_name, scope, done, total, entries_indexed, "query", true, query, &db,
        snapshot_ids, None, None,
    );

    for (i, snap) in snapshot_ids.iter().enumerate() {
        if i > 0 {
            rearm_pending(id)?;
        }
        if get_snapshot_status(&db, snap)? == Some(SnapshotIndexStatus::Complete) {
            done += 1;
            continue;
        }
        let outcome = index_snapshot(cfg, repo_name, &db, snap, id, |n| {
            entries_indexed = n;
            emit_phase(
                app, id, repo_name, scope, done, total, entries_indexed, "build", true, query,
                &db, snapshot_ids, Some(snap.as_str()), Some(&mut build_throttle),
            );
        })?;
        match outcome {
            IndexSnapshotOutcome::Cancelled => {
                let (matches, truncated) =
                    gather(&db, query, snapshot_ids, Some(snap.as_str()))?;
                emit_final(
                    app, id, repo_name, scope, done, total, entries_indexed, true, truncated,
                    &matches, "cancelled",
                );
                return Ok(IndexedSearchResult {
                    matches,
                    partial: true,
                    truncated,
                });
            }
            IndexSnapshotOutcome::JoinedComplete | IndexSnapshotOutcome::Complete => {
                done += 1;
            }
        }
        emit_phase(
            app, id, repo_name, scope, done, total, entries_indexed, "query", true, query, &db,
            snapshot_ids, None, None,
        );
    }

    let partial = snapshot_ids.iter().any(|s| {
        get_snapshot_status(&db, s).ok().flatten() != Some(SnapshotIndexStatus::Complete)
    });
    let (matches, truncated) = gather(&db, query, snapshot_ids, None)?;
    emit_final(
        app, id, repo_name, scope, done, total, entries_indexed, partial, truncated, &matches,
        "done",
    );
    Ok(IndexedSearchResult {
        matches,
        partial,
        truncated,
    })
}

fn to_find(entries: Vec<IndexEntry>) -> Vec<FindMatch> {
    entries.into_iter().map(|e| FindMatch {
        snapshot_id: e.snapshot_id, path: e.path, name: e.name, is_dir: e.is_dir,
    }).collect()
}

fn gather(
    db: &SearchIndexDb,
    query: &str,
    snapshot_ids: &[String],
    provisional: Option<&str>,
) -> Result<(Vec<FindMatch>, bool), String> {
    let mut entries = query_complete(db, query, snapshot_ids)?;
    if let Some(snap) = provisional {
        if get_snapshot_status(db, snap)? != Some(SnapshotIndexStatus::Complete) {
            entries.extend(query_provisional(db, query, snap)?);
        }
    }
    Ok(cap_matches(to_find(entries)))
}

fn emit_phase(
    app: &AppHandle,
    action_id: &str,
    repo_name: &str,
    scope: &str,
    done: u32,
    total: u32,
    entries_indexed: u64,
    phase: &str,
    partial: bool,
    query: &str,
    db: &SearchIndexDb,
    snapshot_ids: &[String],
    provisional: Option<&str>,
    throttle: Option<&mut BuildEmitThrottle>,
) {
    let Ok((matches, truncated)) = gather(db, query, snapshot_ids, provisional) else {
        return;
    };
    let payload = SearchIndexProgress {
        action_id: action_id.into(),
        repo_name: repo_name.into(),
        scope: scope.into(),
        snapshots_done: done,
        snapshots_total: total,
        entries_indexed,
        partial,
        truncated,
        phase: phase.into(),
        matches: Some(matches),
    };
    if let Some(t) = throttle {
        emit_progress_build_throttled(app, t, &payload);
    } else {
        emit_progress(app, &payload);
    }
}

fn emit_final(
    app: &AppHandle, action_id: &str, repo_name: &str, scope: &str, done: u32, total: u32,
    entries_indexed: u64, partial: bool, truncated: bool, matches: &[FindMatch], phase: &str,
) {
    emit_progress(app, &SearchIndexProgress {
        action_id: action_id.into(), repo_name: repo_name.into(), scope: scope.into(),
        snapshots_done: done, snapshots_total: total, entries_indexed, partial, truncated,
        phase: phase.into(), matches: Some(matches.to_vec()),
    });
}
