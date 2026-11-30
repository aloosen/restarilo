use std::process::{Child, ExitStatus};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const POLL_MS: u64 = 20;

enum Slot {
    Pending { id: String },
    Running { id: String, child: Child, cancelled: bool },
    Completing { id: String, cancelled: bool },
    Finishing { id: String },
}

static ACTIVE: OnceLock<Mutex<Option<Slot>>> = OnceLock::new();

fn active() -> &'static Mutex<Option<Slot>> {
    ACTIVE.get_or_init(|| Mutex::new(None))
}

fn same_id(s: &Slot, action_id: &str) -> bool {
    matches!(
        s,
        Slot::Pending { id }
            | Slot::Running { id, .. }
            | Slot::Completing { id, .. }
            | Slot::Finishing { id }
            if id == action_id
    )
}

pub fn begin_action(action_id: String) -> Result<(), String> {
    if action_id.is_empty() {
        return Err("action id must not be empty".into());
    }
    let mut g = active().lock().map_err(|_| "action lock poisoned")?;
    if g.is_some() {
        return Err("another action is already in progress".into());
    }
    *g = Some(Slot::Pending { id: action_id });
    Ok(())
}

pub fn cancel_action(action_id: String) -> Result<(), String> {
    let mut g = active().lock().map_err(|_| "action lock poisoned")?;
    match g.as_mut() {
        Some(Slot::Pending { id }) if *id == action_id => *g = None,
        Some(Slot::Running { id, child, cancelled }) if *id == action_id => {
            *cancelled = true;
            let _ = child.kill();
        }
        Some(Slot::Completing { id, cancelled }) if *id == action_id => *cancelled = true,
        _ => {}
    }
    Ok(())
}

/// True when the slot is gone or marked cancelled (joiner / wait loops).
pub fn cancel_requested(action_id: &str) -> bool {
    let Ok(g) = active().lock() else {
        return true;
    };
    match g.as_ref() {
        None => true,
        Some(Slot::Pending { id }) => id != action_id,
        Some(Slot::Running { id, cancelled, .. }) => id != action_id || *cancelled,
        Some(Slot::Completing { id, cancelled }) => id != action_id || *cancelled,
        Some(Slot::Finishing { id }) => id != action_id,
    }
}

/// After a child exits into Completing, return the same id to Pending for the next spawn.
pub fn rearm_pending(action_id: &str) -> Result<(), String> {
    let mut g = active().lock().map_err(|_| "action lock poisoned")?;
    match g.as_ref() {
        Some(Slot::Completing { id, cancelled: false }) if id == action_id => {
            *g = Some(Slot::Pending {
                id: action_id.to_string(),
            });
            Ok(())
        }
        Some(Slot::Completing { id, cancelled: true }) if id == action_id => {
            Err("CANCELLED: cancelled before rearm".into())
        }
        Some(Slot::Pending { id }) if id == action_id => Ok(()),
        None => Err("CANCELLED: action cancelled".into()),
        _ => Err("action not ready to rearm".into()),
    }
}

pub fn release_action(action_id: &str) {
    let Ok(mut g) = active().lock() else {
        return;
    };
    if !g.as_ref().is_some_and(|s| same_id(s, action_id)) {
        return;
    }
    if let Some(Slot::Running { mut child, .. }) = g.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub fn commit_finish(action_id: &str) -> Result<(), String> {
    let mut g = active().lock().map_err(|_| "action lock poisoned")?;
    match g.as_ref() {
        Some(Slot::Completing { id, cancelled: true }) if id == action_id => {
            Err("CANCELLED: cancelled before finish".into())
        }
        Some(Slot::Completing { id, cancelled: false }) if id == action_id => {
            *g = Some(Slot::Finishing {
                id: action_id.to_string(),
            });
            Ok(())
        }
        None => Err("CANCELLED: action cancelled".into()),
        _ => Err("action not ready to finish".into()),
    }
}

pub fn ensure_slot(action_id: Option<String>) -> Result<String, String> {
    match action_id {
        Some(id) => {
            let g = active().lock().map_err(|_| "action lock poisoned")?;
            match g.as_ref() {
                Some(Slot::Pending { id: p }) if *p == id => Ok(id),
                Some(Slot::Pending { .. }) => Err("pending action id mismatch".into()),
                Some(Slot::Running { .. } | Slot::Completing { .. } | Slot::Finishing { .. }) => {
                    Err("action already running".into())
                }
                None => Err(format!("CANCELLED: no pending action for id '{id}'")),
            }
        }
        None => {
            let id = format!("ephemeral-{}", std::process::id());
            begin_action(id.clone())?;
            Ok(id)
        }
    }
}

pub(crate) fn install_running(action_id: &str, child: Child) -> Result<(), String> {
    let mut g = active().lock().map_err(|_| "action lock poisoned")?;
    if !matches!(g.as_ref(), Some(Slot::Pending { id }) if id == action_id) {
        let mut child = child;
        let _ = child.kill();
        let _ = child.wait();
        return Err("CANCELLED: action was cancelled before spawn".into());
    }
    *g = Some(Slot::Running {
        id: action_id.to_string(),
        child,
        cancelled: false,
    });
    Ok(())
}

pub(crate) fn poll_exit(action_id: &str) -> Result<(ExitStatus, bool), String> {
    loop {
        let done = {
            let mut g = active().lock().map_err(|_| "action lock poisoned")?;
            match g.as_mut() {
                Some(Slot::Running { id, child, cancelled }) if id == action_id => {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            let c = *cancelled;
                            *g = Some(Slot::Completing {
                                id: action_id.to_string(),
                                cancelled: c,
                            });
                            Some(Ok((status, c)))
                        }
                        Ok(None) => None,
                        Err(e) => Some(Err(format!("failed to wait for process: {e}"))),
                    }
                }
                _ => Some(Err("CANCELLED: action cancelled".into())),
            }
        };
        match done {
            Some(r) => return r,
            None => thread::sleep(Duration::from_millis(POLL_MS)),
        }
    }
}

pub(crate) fn slot_completing_cancelled(action_id: &str) -> bool {
    matches!(
        active().lock().ok().as_deref().and_then(|g| g.as_ref()),
        Some(Slot::Completing { id, cancelled: true }) if id == action_id
    )
}

#[cfg(test)]
#[path = "restic_killable_tests.rs"]
mod tests;
