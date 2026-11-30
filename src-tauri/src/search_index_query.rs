//! Query helpers over indexed snapshot entries.

use crate::search_index_db::SearchIndexDb;
use crate::search_index_emit::SEARCH_DISPLAY_CAP;
use crate::search_index_filter::is_index_hit;
use crate::search_index_store::IndexEntry;

/// Hits from snapshots marked complete only.
pub fn query_complete(
    db: &SearchIndexDb,
    query: &str,
    snapshot_ids: &[String],
) -> Result<Vec<IndexEntry>, String> {
    query_filtered(db, query, snapshot_ids, true)
}

/// Hits for one snapshot regardless of status (progressive UI).
pub fn query_provisional(
    db: &SearchIndexDb,
    query: &str,
    snapshot_id: &str,
) -> Result<Vec<IndexEntry>, String> {
    query_filtered(db, query, &[snapshot_id.to_string()], false)
}

fn query_filtered(
    db: &SearchIndexDb,
    query: &str,
    snapshot_ids: &[String],
    complete_only: bool,
) -> Result<Vec<IndexEntry>, String> {
    if snapshot_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = (1..=snapshot_ids.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let join = if complete_only {
        "INNER JOIN snapshots s ON s.snapshot_id = e.snapshot_id AND s.status = 'complete'"
    } else {
        ""
    };
    let sql = format!(
        "SELECT e.snapshot_id, e.path, e.name, e.is_dir FROM entries e {join} \
         WHERE e.snapshot_id IN ({placeholders})"
    );
    let mut stmt = db.connection().prepare(&sql).map_err(|e| e.to_string())?;
    let params_owned: Vec<&dyn rusqlite::types::ToSql> = snapshot_ids
        .iter()
        .map(|s| s as &dyn rusqlite::types::ToSql)
        .collect();
    let rows = stmt
        .query_map(params_owned.as_slice(), |row| {
            Ok(IndexEntry {
                snapshot_id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                is_dir: row.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(|e| e.to_string())?;
    let limit = SEARCH_DISPLAY_CAP + 1;
    let mut out = Vec::new();
    for row in rows {
        let entry = row.map_err(|e| e.to_string())?;
        if is_index_hit(query, &entry.path) {
            out.push(entry);
            if out.len() >= limit {
                break;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search_index_db::SearchIndexDb;
    use crate::search_index_emit::cap_matches;
    use crate::search_index_store::{begin_snapshot_build, insert_entries, mark_snapshot_complete};
    use crate::restic_find::FindMatch;

    #[test]
    fn early_stop_sets_truncated_via_cap() {
        let root = std::env::temp_dir().join(format!(
            "restarilo-query-cap-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let db = SearchIndexDb::open(&root, "repo-q").unwrap();
        begin_snapshot_build(&db, "snap").unwrap();
        let n = SEARCH_DISPLAY_CAP + 5;
        let entries: Vec<_> = (0..n)
            .map(|i| IndexEntry {
                snapshot_id: "snap".into(),
                path: format!("/p/hit{i}.txt"),
                name: format!("hit{i}.txt"),
                is_dir: false,
            })
            .collect();
        insert_entries(&db, "snap", &entries).unwrap();
        mark_snapshot_complete(&db, "snap").unwrap();
        let ids = vec!["snap".into()];
        let hits = query_complete(&db, "hit", &ids).unwrap();
        assert_eq!(hits.len(), SEARCH_DISPLAY_CAP + 1);
        let find_hits: Vec<FindMatch> = hits
            .into_iter()
            .map(|e| FindMatch {
                snapshot_id: e.snapshot_id,
                path: e.path,
                name: e.name,
                is_dir: e.is_dir,
            })
            .collect();
        let (shown, truncated) = cap_matches(find_hits);
        assert!(truncated);
        assert_eq!(shown.len(), SEARCH_DISPLAY_CAP);
        let _ = std::fs::remove_dir_all(&root);
    }
}
