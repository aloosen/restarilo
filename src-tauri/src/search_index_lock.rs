//! Per-snapshot OS advisory writer locks under `locks/<snapshot_id>.lock`.

use crate::search_index_db::SearchIndexDb;
use crate::search_index_store::{get_snapshot_status, SnapshotIndexStatus};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

const POLL_MS: u64 = 50;

#[cfg(windows)]
#[path = "search_index_lock_win.rs"]
mod win;

pub struct SnapshotLockGuard {
    file: File,
    path: PathBuf,
}

impl SnapshotLockGuard {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SnapshotLockGuard {
    fn drop(&mut self) {
        let _ = unlock_file(&self.file);
    }
}

pub enum TryLock {
    Acquired(SnapshotLockGuard),
    Busy,
}

pub enum JoinOutcome {
    Complete,
    Takeover(SnapshotLockGuard),
    Cancelled,
}

pub fn try_acquire_snapshot_lock(
    locks_dir: &Path,
    snapshot_id: &str,
) -> Result<TryLock, String> {
    let path = lock_path(locks_dir, snapshot_id)?;
    let file = open_lock_file(&path)?;
    match try_lock_exclusive(&file)? {
        true => Ok(TryLock::Acquired(SnapshotLockGuard { file, path })),
        false => Ok(TryLock::Busy),
    }
}

pub fn join_until_lock(
    locks_dir: &Path,
    snapshot_id: &str,
    db: &SearchIndexDb,
    mut cancel: impl FnMut() -> bool,
) -> Result<JoinOutcome, String> {
    loop {
        if cancel() {
            return Ok(JoinOutcome::Cancelled);
        }
        match try_acquire_snapshot_lock(locks_dir, snapshot_id)? {
            TryLock::Busy => thread::sleep(Duration::from_millis(POLL_MS)),
            TryLock::Acquired(guard) => {
                return match get_snapshot_status(db, snapshot_id)? {
                    Some(SnapshotIndexStatus::Complete) => Ok(JoinOutcome::Complete),
                    _ => Ok(JoinOutcome::Takeover(guard)),
                };
            }
        }
    }
}

fn lock_path(locks_dir: &Path, snapshot_id: &str) -> Result<PathBuf, String> {
    if snapshot_id.is_empty()
        || snapshot_id.contains('/')
        || snapshot_id.contains('\\')
        || snapshot_id.contains("..")
    {
        return Err("invalid snapshot id for lock file".into());
    }
    Ok(locks_dir.join(format!("{snapshot_id}.lock")))
}

fn open_lock_file(path: &Path) -> Result<File, String> {
    let created = !path.is_file();
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("open lock {}: {e}", path.display()))?;
    if created {
        chmod_lock_660(path)?;
    }
    Ok(file)
}

fn chmod_lock_660(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)
            .map_err(|e| format!("stat lock: {e}"))?
            .permissions();
        perms.set_mode(0o660);
        std::fs::set_permissions(path, perms).map_err(|e| format!("chmod lock: {e}"))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn try_lock_exclusive(file: &File) -> Result<bool, String> {
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { flock(file.as_raw_fd(), 2 | 4) };
        if rc == 0 {
            return Ok(true);
        }
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::WouldBlock
            || err.raw_os_error() == Some(11)
            || err.raw_os_error() == Some(35)
        {
            return Ok(false);
        }
        return Err(format!("flock: {err}"));
    }
    #[cfg(windows)]
    {
        return win::try_lock(file);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Err("snapshot locks unsupported on this platform".into())
    }
}

fn unlock_file(file: &File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { flock(file.as_raw_fd(), 8) };
        return if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        };
    }
    #[cfg(windows)]
    {
        return win::unlock(file);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Ok(())
    }
}

#[cfg(unix)]
#[link(name = "c")]
unsafe extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

#[cfg(test)]
#[path = "search_index_lock_tests.rs"]
mod tests;
