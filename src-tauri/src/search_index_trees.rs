//! Complete directory listings keyed by restic tree ID in the shared search index.

use crate::restic_tree::TreeChild;
use crate::tree_disk_cache::is_tree_id;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TREES_FORMAT_VERSION: i64 = 1;

pub const TREES_DDL: &str = "CREATE TABLE IF NOT EXISTS trees (
            tree_id TEXT PRIMARY KEY NOT NULL,
            format_version INTEGER NOT NULL,
            children_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )";

#[derive(Serialize, Deserialize)]
struct StoredChild {
    name: String,
    is_dir: bool,
    #[serde(default)]
    entry_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mtime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subtree: Option<String>,
}

pub fn put_listing(conn: &Connection, tree_id: &str, children: &[TreeChild]) -> Result<(), String> {
    if !is_tree_id(tree_id) {
        return Err("invalid tree id".into());
    }
    let stored: Vec<StoredChild> = children
        .iter()
        .map(|c| StoredChild {
            name: c.name.clone(),
            is_dir: c.is_dir,
            entry_type: c.entry_type.clone(),
            size: c.size,
            mtime: c.mtime.clone(),
            subtree: c.subtree.clone(),
        })
        .collect();
    let children_json = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO trees(tree_id, format_version, children_json, updated_at) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(tree_id) DO UPDATE SET \
         format_version = excluded.format_version, \
         children_json = excluded.children_json, \
         updated_at = excluded.updated_at",
        params![
            tree_id.to_lowercase(),
            TREES_FORMAT_VERSION,
            children_json,
            now_secs()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_listing(conn: &Connection, tree_id: &str) -> Option<Vec<TreeChild>> {
    if !is_tree_id(tree_id) {
        return None;
    }
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT format_version, children_json FROM trees WHERE tree_id = ?1",
            params![tree_id.to_lowercase()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()?;
    let (format_version, children_json) = row?;
    if format_version != TREES_FORMAT_VERSION {
        return None;
    }
    let stored: Vec<StoredChild> = serde_json::from_str(&children_json).ok()?;
    Some(
        stored
            .into_iter()
            .map(|c| {
                let entry_type = if c.entry_type.is_empty() {
                    if c.is_dir {
                        "dir".into()
                    } else {
                        "file".into()
                    }
                } else {
                    c.entry_type
                };
                TreeChild {
                    name: c.name,
                    is_dir: c.is_dir,
                    entry_type,
                    size: c.size,
                    mtime: c.mtime,
                    subtree: c.subtree,
                }
            })
            .collect(),
    )
}

fn now_secs() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn open_with_trees() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(TREES_DDL).unwrap();
        conn
    }

    fn sample_children() -> Vec<TreeChild> {
        vec![
            TreeChild {
                name: "a.txt".into(),
                is_dir: false,
                entry_type: "file".into(),
                size: Some(12),
                mtime: Some("2024-01-01T00:00:00Z".into()),
                subtree: None,
            },
            TreeChild {
                name: "docs".into(),
                is_dir: true,
                entry_type: "dir".into(),
                size: None,
                mtime: None,
                subtree: Some("a".repeat(64)),
            },
        ]
    }

    #[test]
    fn put_get_roundtrip() {
        let conn = open_with_trees();
        let tid = "b".repeat(64);
        put_listing(&conn, &tid, &sample_children()).unwrap();
        let got = get_listing(&conn, &tid).expect("hit");
        assert_eq!(got, sample_children());
    }

    #[test]
    fn missing_and_invalid() {
        let conn = open_with_trees();
        assert!(get_listing(&conn, &"c".repeat(64)).is_none());
        assert!(put_listing(&conn, "short", &[]).is_err());
        assert!(get_listing(&conn, "short").is_none());
    }

    #[test]
    fn bad_json_is_miss() {
        let conn = open_with_trees();
        let tid = "d".repeat(64);
        conn.execute(
            "INSERT INTO trees(tree_id, format_version, children_json, updated_at) \
             VALUES (?1, 1, 'not-json', '0')",
            params![tid],
        )
        .unwrap();
        assert!(get_listing(&conn, &tid).is_none());
    }

    #[test]
    fn format_mismatch_is_miss() {
        let conn = open_with_trees();
        let tid = "e".repeat(64);
        conn.execute(
            "INSERT INTO trees(tree_id, format_version, children_json, updated_at) \
             VALUES (?1, 99, '[]', '0')",
            params![tid],
        )
        .unwrap();
        assert!(get_listing(&conn, &tid).is_none());
    }
}
