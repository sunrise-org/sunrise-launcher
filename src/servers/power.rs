//! Stopping a server that no longer stops by itself: its supervisor and engine are killed.
//!
//! The control API has no route for this, so the launcher kills the two processes the status named.
//! A process number is only good while its process lives: before killing, the server is asked again
//! (or, when it doesn't answer, its lock is checked), so a number the system has since given to
//! another program is never killed.

use super::*;

/// Kills the server in `dir` whose status named `pids` (supervisor, engine): the supervisor first, so
/// it can't start the engine again, then the engine. Nothing is killed when the server now runs other
/// processes; when nothing runs any more, or the server says it has stopped, there is nothing to
/// do.
pub fn force_stop(dir: &Path, pids: (u64, u64)) -> Result<(), Problem> {
    match Api::open(dir).and_then(|api| api.status()) {
        Some(now) if now.processes == Some(pids) => {}
        // It stopped by itself since it was looked at: what was asked for is done.
        Some(now) if !now.running() => return Ok(()),
        Some(_) => {
            return Err(Problem::plain(tr(
                "The server changed since it was last checked. Look at it again before stopping it.",
            )));
        }
        // Nobody holds the lock: the supervisor is gone, and the numbers may name other programs now.
        None if supervisor_gone(dir) => return Ok(()),
        None => {}
    }
    kill(pids.0)?;
    kill(pids.1)
}

/// Whether no supervisor runs the server in `dir`: a live one holds `.sunrise/lock`.
pub(super) fn supervisor_gone(dir: &Path) -> bool {
    match fs::File::open(dir.join(".sunrise/lock")) {
        Ok(lock) => lock.try_lock_shared().is_ok(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

fn unkillable(pid: u64) -> Problem {
    Problem::plain(trf(
        "The server's process {pid} couldn't be stopped.",
        &[("pid", &pid.to_string())],
    ))
}

/// Kills one process; one that has already ended is fine.
#[cfg(unix)]
pub(super) fn kill(pid: u64) -> Result<(), Problem> {
    // 0 and negative numbers name whole process groups, 1 is init, and the launcher is not a server.
    let raw = libc::pid_t::try_from(pid).map_err(|_| unkillable(pid))?;
    if raw <= 1 || pid == u64::from(std::process::id()) {
        return Err(unkillable(pid));
    }
    // SAFETY: `raw` names one process (checked above); kill only sends it a signal.
    if unsafe { libc::kill(raw, libc::SIGKILL) } == 0 {
        return Ok(());
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Ok(()),
        _ => Err(unkillable(pid)),
    }
}

/// Kills one process and those it started; one that has already ended is fine.
#[cfg(windows)]
pub(super) fn kill(pid: u64) -> Result<(), Problem> {
    // taskkill's exit code when no process has the number.
    const NOT_FOUND: i32 = 128;
    if pid == 0 || pid == u64::from(std::process::id()) {
        return Err(unkillable(pid));
    }
    let status = crate::process::command(crate::process::taskkill())
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| unkillable(pid))?;
    if status.success() || status.code() == Some(NOT_FOUND) {
        Ok(())
    } else {
        Err(unkillable(pid))
    }
}

#[cfg(test)]
mod tests;
