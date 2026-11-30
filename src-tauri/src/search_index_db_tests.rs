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
    let v1_mode = fs::metadata(root.join("v1")).unwrap().permissions().mode() & 0o777;
    assert_eq!(v1_mode, 0o770, "v1 must be group-traversable, got {v1_mode:#o}");
    let locks_mode = fs::metadata(db.locks_dir()).unwrap().permissions().mode() & 0o777;
    assert_eq!(locks_mode, 0o770, "locks mode {locks_mode:#o}");
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn reopen_does_not_chmod_existing() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp_root();
    let _ = fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "repo-keep").expect("open1");
    let db_path = db.root().join("index.sqlite");
    drop(db);
    fs::set_permissions(&db_path, fs::Permissions::from_mode(0o640)).unwrap();
    fs::set_permissions(
        root.join("v1").join("repo-keep"),
        fs::Permissions::from_mode(0o750),
    )
    .unwrap();
    let db2 = SearchIndexDb::open(&root, "repo-keep").expect("open2");
    drop(db2);
    let mode = fs::metadata(&db_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640, "db mode must stay {mode:#o}");
    let dir_mode = fs::metadata(root.join("v1").join("repo-keep"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o750, "dir mode must stay {dir_mode:#o}");
    let _ = fs::remove_dir_all(&root);
}
