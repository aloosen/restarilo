use super::*;
use crate::restic_cmd::SnapshotRow;
use crate::search_index_store::begin_snapshot_build;

#[test]
fn parses_file_and_dir_lines() {
    let file = r#"{"name":"a.txt","type":"file","path":"/backup/a.txt"}"#;
    let dir = r#"{"name":"docs","type":"dir","path":"/backup/docs"}"#;
    let f = entry_from_ls_line("s1", file).unwrap();
    assert!(!f.is_dir);
    assert_eq!(f.name, "a.txt");
    let d = entry_from_ls_line("s1", dir).unwrap();
    assert!(d.is_dir);
}

#[test]
fn complete_under_direct_lock_skips_rebuild() {
    let root = std::env::temp_dir().join(format!(
        "restarilo-build-complete-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "repo-b").unwrap();
    begin_snapshot_build(&db, "snap-c").unwrap();
    insert_entries(
        &db,
        "snap-c",
        &[IndexEntry {
            snapshot_id: "snap-c".into(),
            path: "/a/report.txt".into(),
            name: "report.txt".into(),
            is_dir: false,
        }],
    )
    .unwrap();
    mark_snapshot_complete(&db, "snap-c").unwrap();
    let before: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE snapshot_id = 'snap-c'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(before, 1);
    match acquire_build_guard(&db, "snap-c", "action-test").unwrap() {
        AcquireBuild::JoinedComplete => {}
        AcquireBuild::Ready(_) => panic!("expected JoinedComplete without rebuild"),
        AcquireBuild::Cancelled => panic!("unexpected cancel"),
    }
    let after: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE snapshot_id = 'snap-c'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(after, 1);
    assert_eq!(
        get_snapshot_status(&db, "snap-c").unwrap(),
        Some(SnapshotIndexStatus::Complete)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_snapshot_tree_errors() {
    let rows: Vec<SnapshotRow> = vec![];
    let err = tree_id_from_rows(&rows, "deadbeef").unwrap_err();
    assert!(err.contains("not found"));
}

#[test]
fn resolution_failure_does_not_mark_complete() {
    let root = std::env::temp_dir().join(format!(
        "restarilo-build-resolve-fail-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "repo-rf").unwrap();
    // Simulate what index_snapshot does on resolve failure after Ready:
    // abort_partial leaves failed, never complete.
    begin_snapshot_build(&db, "missing").unwrap();
    mark_snapshot_failed(&db, "missing").unwrap();
    assert_ne!(
        get_snapshot_status(&db, "missing").unwrap(),
        Some(SnapshotIndexStatus::Complete)
    );
    let _ = std::fs::remove_dir_all(&root);
}
