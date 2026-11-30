use super::*;
use crate::restic_killable_stream::run_command_killable;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

fn test_slot_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn unique_id(tag: &str) -> String {
    format!(
        "{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    )
}

#[test]
fn cancel_while_pending_clears_slot() {
    let _g = test_slot_lock().lock().unwrap();
    let id = unique_id("pend");
    begin_action(id.clone()).unwrap();
    assert!(!cancel_requested(&id));
    cancel_action(id.clone()).unwrap();
    assert!(cancel_requested(&id));
    assert!(ensure_slot(Some(id)).unwrap_err().starts_with("CANCELLED:"));
}

#[test]
fn single_child_cancel_while_running() {
    let _g = test_slot_lock().lock().unwrap();
    let id = unique_id("run");
    begin_action(id.clone()).unwrap();
    let id2 = id.clone();
    let h = thread::spawn(move || {
        thread::sleep(Duration::from_millis(30));
        let _ = cancel_action(id2);
    });
    let mut cmd = Command::new("sleep");
    cmd.arg("5");
    let err = run_command_killable(&mut cmd, &id).unwrap_err();
    assert!(err.contains("CANCELLED"), "{err}");
    h.join().unwrap();
    release_action(&id);
}

#[test]
fn two_sequential_children_with_rearm() {
    let _g = test_slot_lock().lock().unwrap();
    let id = unique_id("seq");
    begin_action(id.clone()).unwrap();
    let mut c1 = Command::new("printf");
    c1.arg("one");
    assert_eq!(run_command_killable(&mut c1, &id).unwrap(), "one");
    rearm_pending(&id).unwrap();
    ensure_slot(Some(id.clone())).unwrap();
    let mut c2 = Command::new("printf");
    c2.arg("two");
    assert_eq!(run_command_killable(&mut c2, &id).unwrap(), "two");
    release_action(&id);
}
