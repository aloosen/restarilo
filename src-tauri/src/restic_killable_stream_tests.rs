use super::*;
use crate::restic_killable::{begin_action, rearm_pending, release_action};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

fn test_slot_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn wait_begin(id: &str) {
    for _ in 0..100 {
        if begin_action(id.to_string()).is_ok() {
            return;
        }
        // Another test may hold the global slot; wait briefly.
        thread::sleep(Duration::from_millis(10));
        release_action(id);
    }
    begin_action(id.to_string()).expect("begin_action");
}

#[test]
fn stream_two_children_collect_lines() {
    let _g = test_slot_lock().lock().unwrap();
    let id = format!(
        "stream-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    wait_begin(&id);
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = lines.clone();
    let mut c1 = Command::new("printf");
    c1.arg("a\nb\n");
    run_command_killable_stream(&mut c1, &id, |l| {
        sink.lock().unwrap().push(l.to_string());
        Ok(())
    })
    .unwrap();
    rearm_pending(&id).unwrap();
    let sink = lines.clone();
    let mut c2 = Command::new("printf");
    c2.arg("c\n");
    run_command_killable_stream(&mut c2, &id, |l| {
        sink.lock().unwrap().push(l.to_string());
        Ok(())
    })
    .unwrap();
    release_action(&id);
    assert_eq!(*lines.lock().unwrap(), vec!["a", "b", "c"]);
}
