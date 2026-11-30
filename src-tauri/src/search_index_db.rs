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
        let db_existed = db_path.is_file();
        if !db_existed {
            create_file_shared(&db_path)?;
        }
        let conn = Connection::open(&db_path).map_err(|e| format!("open index.sqlite: {e}"))?;
        let wal = sidecar(&db_path, "-wal");
        let shm = sidecar(&db_path, "-shm");
        let wal_existed = wal.is_file();
        let shm_existed = shm.is_file();
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| format!("sqlite pragma: {e}"))?;
        chmod_new_sidecars(&wal, &shm, wal_existed, shm_existed)?;
        migrate(&conn)?;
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
        CREATE INDEX IF NOT EXISTS entries_by_name ON entries (snapshot_id, name);
        CREATE INDEX IF NOT EXISTS entries_by_path ON entries (snapshot_id, path);",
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
    let mut missing = Vec::new();
    {
        let mut cur = path.to_path_buf();
        while !cur.exists() {
            missing.push(cur.clone());
            match cur.parent() {
                Some(parent) if parent != cur.as_path() => cur = parent.to_path_buf(),
                _ => break,
            }
        }
    }
    fs::create_dir_all(path).map_err(|e| format!("mkdir {}: {e}", path.display()))?;
    for dir in missing.into_iter().rev() {
        if dir.is_dir() {
            chmod_shared_dir(&dir)?;
        }
    }
    Ok(())
}

fn create_file_shared(path: &Path) -> Result<(), String> {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("create {}: {e}", path.display()))?;
    chmod_shared_file(path)
}

fn chmod_new_sidecars(
    wal: &Path,
    shm: &Path,
    wal_existed: bool,
    shm_existed: bool,
) -> Result<(), String> {
    if wal.is_file() && !wal_existed {
        chmod_shared_file_eperm_ok(wal)?;
    }
    if shm.is_file() && !shm_existed {
        chmod_shared_file_eperm_ok(shm)?;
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

#[cfg(unix)]
fn chmod_shared_file_eperm_ok(path: &Path) -> Result<(), String> {
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;
    match fs::set_permissions(path, fs::Permissions::from_mode(0o660)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Ok(()),
        Err(e) => Err(format!("chmod file {}: {e}", path.display())),
    }
}

#[cfg(not(unix))]
fn chmod_shared_dir(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(unix))]
fn chmod_shared_file(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(unix))]
fn chmod_shared_file_eperm_ok(path: &Path) -> Result<(), String> {
    chmod_shared_file(path)
}

#[cfg(test)]
#[path = "search_index_db_tests.rs"]
mod tests;
