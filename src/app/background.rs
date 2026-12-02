//! The launcher without a window while a game it started runs. Closing the window then keeps the
//! launcher going, as Prism Launcher does, so the game keeps its Stop button, its log and its
//! renewed sign-in: a launcher that quit can't reach the game again. Opening the launcher again (a
//! second start, or the Dock on macOS) brings the window back; once the game no longer needs it,
//! the launcher quits as the closed window asked, and a downloaded update goes in then.
use super::*;
use gpui::{AnyWindowHandle, Entity};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The launcher kept without a window, while it is.
struct Windowless(Entity<Launcher>);

impl gpui::Global for Windowless {}

/// In the data folder: the windowless launcher's process ID, there while it runs without one.
const MARKER: &str = "launcher-windowless.pid";
/// In the data folder: a second start's request that the windowless launcher show its window.
const SHOW: &str = "launcher-show-window";
/// How long a second start waits for the windowless launcher to take its request.
const ANSWER_WAIT: Duration = Duration::from_secs(3);

fn marker() -> PathBuf {
    backend::data_dir().join(MARKER)
}

fn show_request() -> PathBuf {
    backend::data_dir().join(SHOW)
}

impl Launcher {
    /// Whether the game this launcher started, or is starting, needs it running: it sees the
    /// game end, keeps its log and renews its sign-in, and a quit would stop a launch being
    /// prepared.
    pub(crate) fn game_needs_launcher(&self) -> bool {
        self.client.is_some() || self.starting_client.is_some() || self.starting_pack.is_some()
    }

    /// Each tick without a window: show it again when asked, or quit once the game no longer
    /// needs the launcher.
    pub(crate) fn tick_windowless(&mut self, cx: &mut Context<Self>) {
        let me = cx.entity_id();
        if !cx
            .try_global::<Windowless>()
            .is_some_and(|kept| kept.0.entity_id() == me)
        {
            return;
        }
        if std::fs::remove_file(show_request()).is_ok() {
            let launcher = cx.entity();
            cx.defer(move |cx| reopen(launcher, cx));
        } else if !self.game_needs_launcher() {
            cx.defer(|cx| {
                leave(cx);
                crate::shut_down(cx);
            });
        }
    }
}

/// [`keep_if_playing`] for the launcher `window` draws, read through the window: only outside an
/// update of that window (GPUI holds a window while it runs one).
pub(crate) fn keep_if_playing_in(window: AnyWindowHandle, cx: &mut App) -> bool {
    window
        .downcast::<crate::window_root::Shell>()
        .and_then(|shell| shell.read(cx).ok())
        .map(|shell| shell.launcher())
        .is_some_and(|launcher| keep_if_playing(launcher, cx))
}

/// Before its window closes: with a game that still needs it, `launcher` stays, without a window.
/// Says whether it stayed.
pub(crate) fn keep_if_playing(launcher: Entity<Launcher>, cx: &mut App) -> bool {
    if !launcher.read(cx).game_needs_launcher() {
        return false;
    }
    cx.set_global(Windowless(launcher));
    // Without the marker a second start opens a launcher of its own, as before: still usable.
    if let Err(error) = std::fs::write(marker(), std::process::id().to_string()) {
        sunrise_launcher::elog!("Could not mark the launcher as running without a window: {error}");
    }
    true
}

/// Whether a launcher is running without its window: the closed window doesn't quit it.
pub(crate) fn is_windowless(cx: &App) -> bool {
    cx.has_global::<Windowless>()
}

/// The window again, for the launcher kept without one (the Dock on macOS).
pub(crate) fn reopen_kept(cx: &mut App) {
    if let Some(launcher) = cx.try_global::<Windowless>().map(|kept| kept.0.clone()) {
        reopen(launcher, cx);
    }
}

fn reopen(launcher: Entity<Launcher>, cx: &mut App) {
    leave(cx);
    super::window::open(cx, Some(launcher));
    cx.activate(true);
}

/// No longer windowless: the marker and any request left for it go.
fn leave(cx: &mut App) {
    if cx.has_global::<Windowless>() {
        cx.remove_global::<Windowless>();
    }
    let _ = std::fs::remove_file(marker());
    let _ = std::fs::remove_file(show_request());
}

/// At a start, before any window: a launcher of this data folder running without its window is
/// asked to show it, and this start ends when it says it will. False when there is none, or it
/// doesn't answer in time (then this start opens its own launcher).
pub(crate) fn hand_over_to_windowless() -> bool {
    hand_over_in(&backend::data_dir(), backend::process_alive, ANSWER_WAIT)
}

fn hand_over_in(data: &std::path::Path, alive: impl Fn(u32) -> bool, wait: Duration) -> bool {
    let marker = data.join(MARKER);
    let Some(pid) = std::fs::read_to_string(&marker)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
    else {
        return false;
    };
    if pid == std::process::id() || !alive(pid) {
        // Left by a launcher that ended without cleaning up (a crash, a kill).
        let _ = std::fs::remove_file(&marker);
        return false;
    }
    let request = data.join(SHOW);
    if std::fs::write(&request, pid.to_string()).is_err() {
        return false;
    }
    let deadline = Instant::now() + wait;
    while Instant::now() < deadline {
        if !request.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    // Nobody took it: a process that only has the old launcher's ID.
    let _ = std::fs::remove_file(&request);
    false
}

#[cfg(test)]
mod tests;
