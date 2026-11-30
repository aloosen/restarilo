use super::*;
use crate::search_index_db::SearchIndexDb;
use crate::search_index_store::{begin_snapshot_build, mark_snapshot_complete};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

#[test]
fn contention_second_try_is_busy() {
    let root = std::env::temp_dir().join(format!("restarilo-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "repo-lock").unwrap();
    let locks = db.locks_dir();
    let g1 = match try_acquire_snapshot_lock(&locks, "snap1").unwrap() {
        TryLock::Acquired(g) => g,
        TryLock::Busy => panic!("first lock should acquire"),
    };
    assert!(matches!(
        try_acquire_snapshot_lock(&locks, "snap1").unwrap(),
        TryLock::Busy
    ));
    drop(g1);
    assert!(matches!(
        try_acquire_snapshot_lock(&locks, "snap1").unwrap(),
        TryLock::Acquired(_)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn takeover_after_abort_status_reread() {
    let root = std::env::temp_dir().join(format!(
        "restarilo-lock-takeover-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let db = SearchIndexDb::open(&root, "repo-take").unwrap();
    let locks = db.locks_dir();
    begin_snapshot_build(&db, "snap-t").unwrap();
    let holder = match try_acquire_snapshot_lock(&locks, "snap-t").unwrap() {
        TryLock::Acquired(g) => g,
        TryLock::Busy => panic!("holder"),
    };
    let barrier = Arc::new(Barrier::new(2));
    let b2 = barrier.clone();
    let locks2 = locks.clone();
    let root2 = root.clone();
    let h = thread::spawn(move || {
        let db2 = SearchIndexDb::open(&root2, "repo-take").unwrap();
        b2.wait();
        join_until_lock(&locks2, "snap-t", &db2, || false).unwrap()
    });
    barrier.wait();
    thread::sleep(Duration::from_millis(80));
    drop(holder);
    match h.join().unwrap() {
        JoinOutcome::Takeover(_g) => {}
        _ => panic!("expected takeover"),
    }
    // Complete path: mark complete under a new holder, joiner should see Complete.
    let g = match try_acquire_snapshot_lock(&locks, "snap-t").unwrap() {
        TryLock::Acquired(g) => g,
        TryLock::Busy => panic!("acquire for complete"),
    };
    mark_snapshot_complete(&db, "snap-t").unwrap();
    drop(g);
    match join_until_lock(&locks, "snap-t", &db, || false).unwrap() {
        JoinOutcome::Complete => {}
        _ => panic!("expected complete"),
    }
    let _ = std::fs::remove_dir_all(&root);
}
