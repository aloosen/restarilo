//! Schema migration for the shared search index SQLite database.

use crate::search_index_trees::TREES_DDL;
use rusqlite::{Connection, OptionalExtension};

pub const SCHEMA_VERSION: i64 = 2;

pub fn migrate(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS snapshots (
            snapshot_id TEXT PRIMARY KEY NOT NULL,
            status TEXT NOT NULL,
            entries_count INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS entries (
            snapshot_id TEXT NOT NULL,
            path TEXT NOT NULL,
            name TEXT NOT NULL,
            is_dir INTEGER NOT NULL,
            PRIMARY KEY (snapshot_id, path)
        );
        CREATE INDEX IF NOT EXISTS entries_by_name ON entries (snapshot_id, name);
        CREATE INDEX IF NOT EXISTS entries_by_path ON entries (snapshot_id, path);",
    )
    .map_err(|e| format!("migrate schema: {e}"))?;
    conn.execute_batch(TREES_DDL)
        .map_err(|e| format!("migrate trees: {e}"))?;
    let ver: Option<i64> = conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("read schema_version: {e}"))?;
    if ver != Some(SCHEMA_VERSION) {
        conn.execute(
            "INSERT INTO meta(key, value) VALUES('schema_version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [SCHEMA_VERSION.to_string()],
        )
        .map_err(|e| format!("write schema_version: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::restic_tree::TreeChild;
    use crate::search_index_trees::{get_listing, put_listing};
    use crate::search_index_db::SearchIndexDb;

    #[test]
    fn v2_creates_trees_and_roundtrips() {
        let root = std::env::temp_dir().join(format!(
            "restarilo-migrate-v2-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let db = SearchIndexDb::open(&root, "repo-v2").unwrap();
        let ver: i64 = db
            .connection()
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ver, 2);
        let tid = "f".repeat(64);
        let kids = vec![TreeChild {
            name: "x".into(),
            is_dir: false,
            entry_type: "file".into(),
            size: Some(1),
            mtime: None,
            subtree: None,
        }];
        put_listing(db.connection(), &tid, &kids).unwrap();
        assert_eq!(get_listing(db.connection(), &tid).unwrap(), kids);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn v1_db_migrates_additively() {
        let root = std::env::temp_dir().join(format!(
            "restarilo-migrate-v1up-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let db_path = {
            let db = SearchIndexDb::open(&root, "repo-up").unwrap();
            // Simulate a v1 DB that already has entries but an older version stamp.
            db.connection()
                .execute(
                    "INSERT INTO meta(key, value) VALUES('schema_version', '1')
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [],
                )
                .unwrap();
            db.connection()
                .execute(
                    "INSERT INTO snapshots(snapshot_id, status, entries_count, updated_at)
                     VALUES ('s1', 'complete', 1, '0')",
                    [],
                )
                .unwrap();
            db.connection()
                .execute(
                    "INSERT INTO entries(snapshot_id, path, name, is_dir)
                     VALUES ('s1', '/a', 'a', 0)",
                    [],
                )
                .unwrap();
            // Drop trees to mimic pre-v2 (IF NOT EXISTS will recreate on reopen).
            let _ = db.connection().execute_batch("DROP TABLE IF EXISTS trees");
            db.root().join("index.sqlite")
        };
        assert!(db_path.is_file());
        let db2 = SearchIndexDb::open(&root, "repo-up").unwrap();
        let ver: i64 = db2
            .connection()
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ver, 2);
        let n: i64 = db2
            .connection()
            .query_row("SELECT COUNT(*) FROM entries WHERE snapshot_id = 's1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(n, 1);
        let tid = "a".repeat(64);
        put_listing(db2.connection(), &tid, &[]).unwrap();
        assert!(get_listing(db2.connection(), &tid).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
