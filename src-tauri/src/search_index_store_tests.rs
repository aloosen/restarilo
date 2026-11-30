use super::*;
use crate::search_index_db::SearchIndexDb;

#[test]
fn complete_query_skips_building() {
    let root = std::env::temp_dir().join(format!(
        "restarilo-store-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "r1").unwrap();
    begin_snapshot_build(&db, "snap-a").unwrap();
    insert_entries(
        &db,
        "snap-a",
        &[IndexEntry {
            snapshot_id: "snap-a".into(),
            path: "/a/report.txt".into(),
            name: "report.txt".into(),
            is_dir: false,
        }],
    )
    .unwrap();
    let ids = vec!["snap-a".into()];
    assert!(query_complete(&db, "report", &ids).unwrap().is_empty());
    assert_eq!(
        query_provisional(&db, "report", "snap-a").unwrap().len(),
        1
    );
    mark_snapshot_complete(&db, "snap-a").unwrap();
    assert_eq!(query_complete(&db, "report", &ids).unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}
