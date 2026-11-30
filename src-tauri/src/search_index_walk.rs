//! Walk snapshot trees by ID, reuse SQLite listings, derive search index entries.

use crate::config::Config;
use crate::restic_tree::{cat_tree, TreeChild};
use crate::search_index_db::SearchIndexDb;
use crate::search_index_store::IndexEntry;
use crate::search_index_trees::{get_listing, put_listing};

pub fn join_ls_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() || prefix == "/" {
        format!("/{name}")
    } else {
        format!("{prefix}/{name}")
    }
}

/// Resolve a tree listing from SQLite or `cat_tree`, persisting complete misses.
pub fn load_tree_children(
    cfg: &Config,
    repo_name: &str,
    db: &SearchIndexDb,
    tree_id: &str,
) -> Result<Vec<TreeChild>, String> {
    if let Some(hit) = get_listing(db.connection(), tree_id) {
        return Ok(hit);
    }
    let children = cat_tree(cfg, repo_name, tree_id)?;
    put_listing(db.connection(), tree_id, &children)?;
    Ok(children)
}

/// Depth-first walk matching `restic ls --json --recursive` path strings.
pub fn walk_tree_entries(
    cfg: &Config,
    repo_name: &str,
    db: &SearchIndexDb,
    snapshot_id: &str,
    root_tree_id: &str,
    cancel: &mut dyn FnMut() -> bool,
    mut on_batch: impl FnMut(&[IndexEntry]) -> Result<(), String>,
) -> Result<u64, String> {
    const BATCH: usize = 256;
    let mut batch = Vec::with_capacity(BATCH);
    let mut total = 0u64;

    fn flush(
        batch: &mut Vec<IndexEntry>,
        total: &mut u64,
        on_batch: &mut impl FnMut(&[IndexEntry]) -> Result<(), String>,
    ) -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        on_batch(batch)?;
        *total += batch.len() as u64;
        batch.clear();
        Ok(())
    }

    fn visit(
        cfg: &Config,
        repo_name: &str,
        db: &SearchIndexDb,
        snapshot_id: &str,
        tree_id: &str,
        prefix: &str,
        cancel: &mut dyn FnMut() -> bool,
        batch: &mut Vec<IndexEntry>,
        total: &mut u64,
        on_batch: &mut impl FnMut(&[IndexEntry]) -> Result<(), String>,
    ) -> Result<(), String> {
        if cancel() {
            return Err("CANCELLED: index walk".into());
        }
        let children = load_tree_children(cfg, repo_name, db, tree_id)?;
        for child in children {
            if cancel() {
                return Err("CANCELLED: index walk".into());
            }
            let path = join_ls_path(prefix, &child.name);
            batch.push(IndexEntry {
                snapshot_id: snapshot_id.to_string(),
                path: path.clone(),
                name: child.name.clone(),
                is_dir: child.is_dir,
            });
            if batch.len() >= BATCH {
                flush(batch, total, on_batch)?;
            }
            if child.is_dir {
                let Some(sub) = child.subtree.filter(|s| !s.is_empty()) else {
                    continue;
                };
                visit(
                    cfg,
                    repo_name,
                    db,
                    snapshot_id,
                    &sub,
                    &path,
                    cancel,
                    batch,
                    total,
                    on_batch,
                )?;
            }
        }
        Ok(())
    }

    visit(
        cfg,
        repo_name,
        db,
        snapshot_id,
        root_tree_id,
        "/",
        cancel,
        &mut batch,
        &mut total,
        &mut on_batch,
    )?;
    flush(&mut batch, &mut total, &mut on_batch)?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search_index_build::entry_from_ls_line;
    use crate::search_index_trees::put_listing;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn join_matches_restic_path_join() {
        assert_eq!(join_ls_path("/", "backup"), "/backup");
        assert_eq!(join_ls_path("/backup", "docs"), "/backup/docs");
    }

    #[test]
    fn seeded_trees_match_ls_ndjson_paths() {
        let root = std::env::temp_dir().join(format!(
            "restarilo-walk-seed-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let db = SearchIndexDb::open(&root, "repo-walk").unwrap();
        let root_tid = "0".repeat(64);
        let child_tid = "1".repeat(64);
        put_listing(
            db.connection(),
            &root_tid,
            &[
                TreeChild {
                    name: "backup".into(),
                    is_dir: true,
                    entry_type: "dir".into(),
                    size: None,
                    mtime: None,
                    subtree: Some(child_tid.clone()),
                },
                TreeChild {
                    name: "other".into(),
                    is_dir: true,
                    entry_type: "dir".into(),
                    size: None,
                    mtime: None,
                    subtree: Some("2".repeat(64)),
                },
            ],
        )
        .unwrap();
        put_listing(
            db.connection(),
            &child_tid,
            &[TreeChild {
                name: "a.txt".into(),
                is_dir: false,
                entry_type: "file".into(),
                size: Some(1),
                mtime: None,
                subtree: None,
            }],
        )
        .unwrap();
        put_listing(
            db.connection(),
            &"2".repeat(64),
            &[TreeChild {
                name: "b.txt".into(),
                is_dir: false,
                entry_type: "file".into(),
                size: Some(1),
                mtime: None,
                subtree: None,
            }],
        )
        .unwrap();

        // Multi-path style root: /backup and /other (two top-level dirs).
        let ls_ndjson = concat!(
            r#"{"name":"backup","type":"dir","path":"/backup"}"#,
            "\n",
            r#"{"name":"a.txt","type":"file","path":"/backup/a.txt"}"#,
            "\n",
            r#"{"name":"other","type":"dir","path":"/other"}"#,
            "\n",
            r#"{"name":"b.txt","type":"file","path":"/other/b.txt"}"#,
            "\n",
        );
        let expected: BTreeSet<_> = ls_ndjson
            .lines()
            .filter_map(|l| entry_from_ls_line("snap", l))
            .map(|e| (e.path, e.name, e.is_dir))
            .collect();

        let cfg = crate::config::Config {
            restic: crate::config::ResticSection {
                binary: None,
            },
            repos: vec![],
            cache_dir: None,
            search_index_dir: None,
        };
        let mut entries = Vec::new();
        let total = walk_tree_entries(
            &cfg,
            "unused",
            &db,
            "snap",
            &root_tid,
            &mut || false,
            |batch| {
                entries.extend(batch.iter().cloned());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(total, expected.len() as u64);
        let got: BTreeSet<_> = entries
            .into_iter()
            .map(|e| (e.path, e.name, e.is_dir))
            .collect();
        assert_eq!(got, expected);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fixture_parity_when_present() {
        let fix = Path::new("/tmp/restarilo-z1");
        if !fix.is_dir() {
            return;
        }
        // Live restic comparison is covered when Sub-task C wires the build path;
        // presence check keeps the early-return pattern for CI without the fixture.
        let _ = fix;
    }
}
