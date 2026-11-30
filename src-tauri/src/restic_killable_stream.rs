//! Buffered and streaming stdout helpers for killable children.

use crate::config::Config;
use crate::restic_cmd::prepare_restic_command;
use crate::restic_killable::{install_running, poll_exit, slot_completing_cancelled};
use std::process::ExitStatus;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::thread;

pub fn run_restic_killable(
    cfg: &Config,
    repo_name: &str,
    args: &[&str],
    action_id: &str,
) -> Result<String, String> {
    let mut cmd = prepare_restic_command(cfg, repo_name)?;
    cmd.args(args);
    run_command_killable(&mut cmd, action_id)
}

/// Spawn killable child and invoke `on_line` for each stdout line until EOF/cancel.
pub fn run_restic_killable_stream<F>(
    cfg: &Config,
    repo_name: &str,
    args: &[&str],
    action_id: &str,
    on_line: F,
) -> Result<(), String>
where
    F: FnMut(&str) -> Result<(), String>,
{
    let mut cmd = prepare_restic_command(cfg, repo_name)?;
    cmd.args(args);
    run_command_killable_stream(&mut cmd, action_id, on_line)
}

pub(crate) fn run_command_killable(cmd: &mut Command, action_id: &str) -> Result<String, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("failed to spawn: {e}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    install_running(action_id, child)?;
    let out_h = thread::spawn(move || read_pipe(stdout));
    let err_h = thread::spawn(move || read_pipe(stderr));
    let (status, at_exit) = poll_exit(action_id)?;
    let out_b = out_h.join().unwrap_or_default();
    let err_b = err_h.join().unwrap_or_default();
    if at_exit || slot_completing_cancelled(action_id) || status_signaled(status) {
        return Err("CANCELLED: restic process killed".into());
    }
    if status.success() {
        return Ok(String::from_utf8_lossy(&out_b).into_owned());
    }
    let err = String::from_utf8_lossy(&err_b);
    let out = String::from_utf8_lossy(&out_b);
    let msg = if err.trim().is_empty() {
        out.trim().to_string()
    } else {
        err.trim().to_string()
    };
    Err(if msg.is_empty() {
        format!("process exited with {status}")
    } else {
        msg
    })
}

pub(crate) fn run_command_killable_stream<F>(
    cmd: &mut Command,
    action_id: &str,
    mut on_line: F,
) -> Result<(), String>
where
    F: FnMut(&str) -> Result<(), String>,
{
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("failed to spawn: {e}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    install_running(action_id, child)?;
    let err_h = thread::spawn(move || read_pipe(stderr));
    let mut line_err: Option<String> = None;
    if let Some(out) = stdout {
        for line in BufReader::new(out).lines() {
            match line {
                Ok(l) => {
                    if let Err(e) = on_line(&l) {
                        line_err = Some(e);
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }
    let err_b = err_h.join().unwrap_or_default();
    let (status, at_exit) = poll_exit(action_id)?;
    if let Some(e) = line_err {
        return Err(e);
    }
    if at_exit || slot_completing_cancelled(action_id) || status_signaled(status) {
        return Err("CANCELLED: restic process killed".into());
    }
    if status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&err_b);
    Err(if err.trim().is_empty() {
        format!("process exited with {status}")
    } else {
        err.trim().to_string()
    })
}

fn read_pipe(pipe: Option<impl Read>) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(mut r) = pipe {
        let _ = r.read_to_end(&mut buf);
    }
    buf
}

fn status_signaled(status: ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal().is_some()
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        false
    }
}

#[cfg(test)]
#[path = "restic_killable_stream_tests.rs"]
mod tests;
