//! A power button pressed on a hosted server (Start, Stop, Restart, Force stop), held until the
//! server shows it heard: the button works meanwhile, so it isn't pressed twice. A stop sent to
//! the server's API is answered at once, but the server only says it is stopping at the next poll.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sunrise_launcher::servers::Status;

/// Which power button was pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::servers_page) enum Press {
    Start,
    Stop,
    Restart,
    ForceStop,
}

/// The longest a press is held once its job is done and the server shows nothing new: past it,
/// the button can be pressed again.
const HOLD: Duration = Duration::from_secs(60);

/// A press on the server in `dir`, and how the server was when it came.
pub(in crate::servers_page) struct Pressed {
    pub(in crate::servers_page) dir: PathBuf,
    pub(in crate::servers_page) press: Press,
    phase: String,
    uptime: Option<u64>,
    had_problem: bool,
    at: Instant,
}

/// What has happened since the press, as the page sees it now.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::servers_page) struct Since<'a> {
    /// The server's last status.
    pub(in crate::servers_page) status: Option<&'a Status>,
    /// This launcher's job on the server still runs.
    pub(in crate::servers_page) job_running: bool,
    /// The page shows a problem.
    pub(in crate::servers_page) problem: bool,
}

impl Pressed {
    pub(in crate::servers_page) fn new(
        dir: PathBuf,
        press: Press,
        status: Option<&Status>,
        problem: bool,
        at: Instant,
    ) -> Self {
        Self {
            dir,
            press,
            phase: status.map_or_else(|| "stopped".into(), |s| s.phase.clone()),
            uptime: status.and_then(|s| s.uptime),
            had_problem: problem,
            at,
        }
    }

    /// Whether the press is on the server in `dir`.
    pub(in crate::servers_page) fn on(&self, dir: &Path) -> bool {
        self.dir == dir
    }

    /// Whether the press has been answered, so its button can rest: the server's phase moved on
    /// (for Restart, past "restarting"), its uptime started over (a restart done), the job ended
    /// in a problem, or [`HOLD`] passed with nothing new. Never while its job still runs.
    pub(in crate::servers_page) fn settled(&self, since: Since<'_>, now: Instant) -> bool {
        if since.job_running {
            return false;
        }
        if since.problem && !self.had_problem {
            return true;
        }
        if now.saturating_duration_since(self.at) > HOLD {
            return true;
        }
        let Some(status) = since.status else {
            return false;
        };
        // A restart is answered once it is over: "restarting" is still on the way.
        let on_the_way = self.press == Press::Restart && status.phase == "restarting";
        if status.phase != self.phase && !on_the_way {
            return true;
        }
        matches!((status.uptime, self.uptime), (Some(now), Some(then)) if now < then)
    }
}

#[cfg(test)]
mod tests;
