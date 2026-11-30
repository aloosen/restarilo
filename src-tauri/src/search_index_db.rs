use rusqlite::{Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: i64 = 1;

pub struct SearchIndexDb {
    conn: Connection,
    root: PathBuf,
}

impl SearchIndexDb {
    pub fn open(index_dir: &Path, repo_id: &str) -> Result<Self, String> {
        if repo_id.trim().is_empty() {
            return Err("empty restic repository id".into());
        }
        let root = index_dir.join("v1").join(repo_id);
        let locks = root.join("locks");
        create_dir_shared(&root)?;
        create_dir_shared(&locks)?;
        let db_path = root.join("index.sqlite");
        let existed = db_path.is_file();
        if !existed {
            create_file_shared(&db_path)?;
        }
        let conn = Connection::open(&db_path).map_err(|e| format!("open index.sqlite: {e}"))?;
        chmod_shared_file(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| format!("sqlite pragma: {e}"))?;
        chmod_wal_shm(&db_path)?;
        migrate(&conn)?;
        chmod_wal_shm(&db_path)?;
        Ok(Self { conn, root })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn locks_dir(&self) -> PathBuf {
        self.root.join("locks")
    }
}

fn migrate(conn: &Connection) -> Result<(), String> {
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
        CREATE INDEX IF NOT EXISTS entries_by_name
            ON entries (snapshot_id, name);
        CREATE INDEX IF NOT EXISTS entries_by_path
            ON entries (snapshot_id, path);",
    )
    .map_err(|e| format!("migrate schema: {e}"))?;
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

fn create_dir_shared(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("mkdir {}: {e}", path.display()))?;
    chmod_shared_dir(path)
}

fn create_file_shared(path: &Path) -> Result<(), String> {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("create {}: {e}", path.display()))?;
    chmod_shared_file(path)
}

fn chmod_wal_shm(db_path: &Path) -> Result<(), String> {
    let wal = sidecar(db_path, "-wal");
    let shm = sidecar(db_path, "-shm");
    if wal.is_file() {
        chmod_shared_file(&wal)?;
    }
    if shm.is_file() {
        chmod_shared_file(&shm)?;
    }
    Ok(())
}

fn sidecar(db_path: &Path, suffix: &str) -> PathBuf {
    let mut s = db_path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

#[cfg(unix)]
fn chmod_shared_dir(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o2770))
        .map_err(|e| format!("chmod dir {}: {e}", path.display()))
}

#[cfg(unix)]
fn chmod_shared_file(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o660))
        .map_err(|e| format!("chmod file {}: {e}", path.display()))
}

#[cfg(not(unix))]
fn chmod_shared_dir(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(unix))]
fn chmod_shared_file(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root() -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("restarilo-search-index-{n}"))
    }

    #[test]
    fn open_migrate_twice_idempotent() {
        let root = temp_root();
        let _ = fs::remove_dir_all(&root);
        let db1 = SearchIndexDb::open(&root, "repo-abc").expect("open1");
        drop(db1);
        let db2 = SearchIndexDb::open(&root, "repo-abc").expect("open2");
        let ver: i64 = db2
            .connection()
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ver, SCHEMA_VERSION);
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn created_files_have_group_rw_bits() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root();
        let _ = fs::remove_dir_all(&root);
        let db = SearchIndexDb::open(&root, "repo-perm").expect("open");
        let db_path = db.root().join("index.sqlite");
        let mode = fs::metadata(&db_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o660, "db mode {mode:#o}");
        let dir_mode = fs::metadata(db.root()).unwrap().permissions().mode() & 0o7777;
        assert_eq!(dir_mode & 0o777, 0o770, "dir mode {dir_mode:#o}");
        let _ = fs::remove_dir_all(&root);
    }
}
