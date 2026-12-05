//! The launcher without a window while a game it started runs. Closing the window then keeps the
//! launcher going, as Prism Launcher does, so the game keeps its Stop button, its log and its
//! renewed sign-in: a launcher that quit can't reach the game again. Opening the launcher again (a
//! second start, or the Dock on macOS) brings the window back, and so does a question only the
//! player can answer; once the game has ended and its play is recorded, the launcher quits as the
//! closed window asked, installing an update the player asked for.
use super::*;
use gpui::Entity;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The app's launcher, from its first window on, and whether it runs without one.
struct Main {
    launcher: Entity<Launcher>,
    windowless: bool,
    /// Quit (Cmd+Q, the menu) is under way: windows closing now don't keep the launcher.
    quitting: bool,
}

impl gpui::Global for Main {}

/// What brings the window back while the launcher has none.
#[derive(Default)]
pub(crate) struct Held {
    /// A sheet's question arrived: the window comes back to ask it.
    ask_player: bool,
    /// The window didn't open: when to try again.
    retry_at: Option<Instant>,
}

/// In the data folder, with a process ID after it: that launcher runs without its window. It holds
/// the launcher's generation, which tells it from a later process given the same ID. Each launcher
/// sharing the folder has its own, and only removes its own.
const MARKER: &str = "launcher-windowless-";
/// In the data folder, followed by the windowless launcher's process ID, its generation and the
/// second start's own token: that start's request that it show its window. One file per request.
const SHOW: &str = "launcher-show-window-";
/// After a request's name: the launcher's answer, once its window is up.
const SHOWN: &str = ".done";
/// After a file's name while it's written: renamed into place whole, never read half written.
const PART: &str = ".part";
/// How long a second start waits for its request to be taken.
const TAKE_WAIT: Duration = Duration::from_secs(3);
/// How long it waits, once the request is taken, for the window to be up.
const SHOW_WAIT: Duration = Duration::from_secs(10);
/// How long a launcher whose window didn't open waits before trying again.
const RETRY_WAIT: Duration = Duration::from_secs(5);

fn marker_in(data: &Path, pid: u32) -> PathBuf {
    data.join(format!("{MARKER}{pid}"))
}

/// The start of the request files' names for launcher `pid` of `generation`.
fn requests_for(pid: u32, generation: &str) -> String {
    format!("{SHOW}{pid}-{generation}-")
}

/// This launcher's marker.
fn marker() -> PathBuf {
    marker_in(&backend::data_dir(), std::process::id())
}

/// A name unique to this process: its ID and when it asked.
fn unique() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    )
}

/// This launcher process's generation.
fn generation() -> &'static str {
    static GENERATION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    GENERATION.get_or_init(unique)
}

/// Writes `path` whole, through a part file renamed into place.
fn publish(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(PART);
    std::fs::write(&part, contents)?;
    std::fs::rename(&part, path)
}

impl Launcher {
    /// Whether the game this launcher started, or is starting, needs it running: it sees the
    /// game end, keeps its log and renews its sign-in, and a quit would stop a launch being
    /// prepared.
    pub(crate) fn game_needs_launcher(&self) -> bool {
        self.client.is_some() || self.starting_client.is_some() || self.starting_pack.is_some()
    }

    /// Whether closing the window leaves this launcher running: a game needs it, a Play is under
    /// way or waiting on a build, or a game that ended is still being recorded.
    fn keeps_running(&self) -> bool {
        self.game_needs_launcher()
            || self.launch_busy()
            || self.finishing_game > 0
            || self.consents.waiting()
            // An update the player asked for, still downloading: it goes in once it's there.
            || (self.restart_for_launcher_update
                && matches!(
                    self.self_update,
                    SelfUpdate::Downloading(..) | SelfUpdate::Discarding
                ))
    }

    /// Whether this launcher runs without its window.
    pub(crate) fn windowless(&self, cx: &App) -> bool {
        is_windowless(cx)
    }

    /// Closes the window once the current update is done, as its X would.
    pub(crate) fn close_window_later(&self, cx: &mut App) {
        cx.defer(close_windows);
    }

    /// A message while windowless: a sheet's question for the player brings the window back. (A
    /// jar question waits in `consents`, which brings it back too.)
    pub(crate) fn note_question(&mut self, msg: &Msg, cx: &App) {
        if is_windowless(cx)
            && matches!(
                msg,
                Msg::ConfirmUnreviewed(..)
                    | Msg::SwitchQuestion(..)
                    | Msg::ProviderSwitchQuestion(..)
                    | Msg::ProviderChoice(..)
                    | Msg::PublisherChangeQuestion(..)
            )
        {
            self.background.ask_player = true;
        }
    }

    /// Each tick without a window: show it again when asked, or quit once nothing needs the
    /// launcher. The update the player asked for goes in then, without a new window.
    pub(crate) fn tick_windowless(&mut self, cx: &mut Context<Self>) {
        if !is_windowless(cx) {
            return;
        }
        let requests = claim_requests(&backend::data_dir(), std::process::id(), generation());
        let ask = (self.background.ask_player || self.consents.waiting())
            && self
                .background
                .retry_at
                .is_none_or(|at| Instant::now() >= at);
        if !requests.is_empty() || ask {
            let launcher = cx.entity();
            cx.defer(move |cx| reopen(launcher, requests, cx));
        } else if !self.keeps_running() {
            let install = self.restart_for_launcher_update;
            cx.defer(move |cx| {
                if install {
                    sunrise_launcher::update_handoff::install_without_restart();
                }
                crate::shut_down(cx);
            });
        }
    }
}

/// The launcher a window was opened for: from then on, closing the window doesn't drop it.
pub(crate) fn remember(launcher: Entity<Launcher>, cx: &mut App) {
    cx.set_global(Main {
        launcher,
        windowless: false,
        quitting: false,
    });
}

/// The launcher's window closed, whichever way (its X, the title bar's, Close Window): it quits,
/// unless something still needs it running, and then it stays without a window.
pub(crate) fn closed(cx: &mut App) {
    if !cx.windows().is_empty() {
        return;
    }
    let Some(main) = cx.try_global::<Main>() else {
        return crate::shut_down(cx);
    };
    if main.windowless || main.quitting {
        return;
    }
    let launcher = main.launcher.clone();
    if !launcher.read(cx).keeps_running() {
        return crate::shut_down(cx);
    }
    cx.global_mut::<Main>().windowless = true;
    // Without the marker a second start opens a launcher of its own, as before: still usable.
    if let Err(error) = publish(&marker(), generation()) {
        sunrise_launcher::elog!("Could not mark the launcher as running without a window: {error}");
    }
}

/// Closes the launcher's window, as its X would: for a close the player asked for while a profile
/// was being deleted.
pub(crate) fn close_windows(cx: &mut App) {
    for window in cx.windows() {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

/// Quit is under way: the windows it closes don't keep the launcher, and no marker stays.
pub(crate) fn quitting(cx: &mut App) {
    if cx.has_global::<Main>() {
        let main = cx.global_mut::<Main>();
        main.quitting = true;
        main.windowless = false;
    }
    forget_marker();
}

/// This launcher's marker goes: it quits (also by a way that skips [`quitting`], the Dock's Quit).
pub(crate) fn forget_marker() {
    let _ = std::fs::remove_file(marker());
}

/// Whether a launcher is running without its window.
pub(crate) fn is_windowless(cx: &App) -> bool {
    cx.try_global::<Main>().is_some_and(|main| main.windowless)
}

/// The window again, for the launcher kept without one (the Dock on macOS).
pub(crate) fn reopen_kept(cx: &mut App) {
    if !is_windowless(cx) {
        return;
    }
    let launcher = cx.global::<Main>().launcher.clone();
    reopen(launcher, Vec::new(), cx);
}

/// Opens a window for `launcher`, then answers `requests` (second starts' request files). A
/// window that doesn't open leaves the launcher as it was; those starts then open their own.
fn reopen(launcher: Entity<Launcher>, requests: Vec<String>, cx: &mut App) {
    if let Err(error) = super::window::open(cx, Some(launcher.clone())) {
        sunrise_launcher::elog!("Could not open the launcher's window again: {error}");
        // A question stays held, asked again at the next try.
        launcher.update(cx, |launcher, _| {
            launcher.background.retry_at = Some(Instant::now() + RETRY_WAIT);
        });
        return;
    }
    if cx.has_global::<Main>() {
        cx.global_mut::<Main>().windowless = false;
    }
    forget_marker();
    let data = backend::data_dir();
    for request in requests {
        let _ = publish(&data.join(format!("{request}{SHOWN}")), "");
    }
    cx.activate(true);
    launcher.update(cx, |launcher, cx| {
        launcher.background.ask_player = false;
        launcher.background.retry_at = None;
        launcher.show_consent(cx);
    });
}

/// The second starts' requests to launcher `pid` of `generation`, claimed: their file names. A
/// request is claimed by removing it, so each is answered once, and never another's.
fn claim_requests(data: &Path, pid: u32, generation: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(data) else {
        return Vec::new();
    };
    let prefix = requests_for(pid, generation);
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix) && !name.ends_with(SHOWN) && !name.ends_with(PART))
        .filter(|name| std::fs::remove_file(data.join(name)).is_ok())
        .collect()
}

/// At a start, before any window: a launcher of this data folder running without its window is
/// asked to show it, and this start ends once that window is up. False when there is none, or
/// none answers in time (then this start opens its own launcher).
pub(crate) fn hand_over_to_windowless() -> bool {
    hand_over_in(
        &backend::data_dir(),
        &unique(),
        backend::process_alive,
        (TAKE_WAIT, SHOW_WAIT),
    )
}

/// `waits`: for a request to be taken, then for the window to be up.
fn hand_over_in(
    data: &Path,
    token: &str,
    alive: impl Fn(u32) -> bool,
    waits: (Duration, Duration),
) -> bool {
    let Ok(entries) = std::fs::read_dir(data) else {
        return false;
    };
    let pids: Vec<u32> = entries
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()?
                .strip_prefix(MARKER)?
                .parse()
                .ok()
        })
        .collect();
    for pid in pids {
        if pid == std::process::id() {
            continue;
        }
        if !alive(pid) {
            // Left by a launcher that ended without cleaning up (a crash, a kill).
            let _ = std::fs::remove_file(marker_in(data, pid));
            continue;
        }
        let Ok(generation) = std::fs::read_to_string(marker_in(data, pid)) else {
            continue;
        };
        let request = format!("{}{token}", requests_for(pid, &generation));
        if ask_to_show(data, &request, waits) {
            return true;
        }
    }
    false
}

/// Publishes `request` and waits for its answer: true once the launcher says its window is up.
fn ask_to_show(data: &Path, request: &str, (take_wait, show_wait): (Duration, Duration)) -> bool {
    let (asked, answer) = (data.join(request), data.join(format!("{request}{SHOWN}")));
    if publish(&asked, "").is_err() {
        return false;
    }
    let started = Instant::now();
    loop {
        if std::fs::remove_file(&answer).is_ok() {
            return true;
        }
        let taken = !asked.exists();
        let wait = if taken {
            take_wait + show_wait
        } else {
            take_wait
        };
        if started.elapsed() > wait {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    // No answer: the request is this start's alone, so it goes, with an answer that came late.
    let _ = std::fs::remove_file(&asked);
    let _ = std::fs::remove_file(&answer);
    false
}

#[cfg(test)]
mod tests;
