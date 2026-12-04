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

/// What waits for the window while the launcher has none.
#[derive(Default)]
pub(crate) struct Held {
    /// Questions that need the window itself to ask them (the jar download prompt).
    prompts: Vec<Msg>,
    /// A question arrived: the window comes back to ask it.
    ask_player: bool,
    /// The window didn't open: when to try again.
    retry_at: Option<Instant>,
}

/// In the data folder, with a process ID after it: that launcher runs without its window. Each
/// launcher sharing the folder has its own, and only removes its own.
const MARKER: &str = "launcher-windowless-";
/// In the data folder, with the windowless launcher's process ID after it: a second start's
/// request that it show its window, holding the start's token.
const SHOW: &str = "launcher-show-window-";
/// After a request's name: the launcher's answer, the token, once its window is up.
const SHOWN: &str = ".done";
/// How long a second start waits for its request to be taken.
const TAKE_WAIT: Duration = Duration::from_secs(3);
/// How long it waits, once the request is taken, for the window to be up.
const SHOW_WAIT: Duration = Duration::from_secs(10);
/// How long a launcher whose window didn't open waits before trying again.
const RETRY_WAIT: Duration = Duration::from_secs(5);

fn marker_in(data: &Path, pid: u32) -> PathBuf {
    data.join(format!("{MARKER}{pid}"))
}

fn request_in(data: &Path, pid: u32) -> PathBuf {
    data.join(format!("{SHOW}{pid}"))
}

fn answer_in(data: &Path, pid: u32) -> PathBuf {
    data.join(format!("{SHOW}{pid}{SHOWN}"))
}

/// This launcher's marker.
fn marker() -> PathBuf {
    marker_in(&backend::data_dir(), std::process::id())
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
            || !self.background.prompts.is_empty()
            // An update the player asked for, still downloading: it goes in once it's there.
            || (self.restart_for_launcher_update
                && matches!(
                    self.self_update,
                    SelfUpdate::Downloading(..) | SelfUpdate::Discarding
                ))
    }

    /// A question to ask in the window (the jar prompt), kept until the window is back to ask
    /// it: it arrived while windowless, or its window closed before the player answered.
    pub(crate) fn hold_prompt(&mut self, prompt: Msg) {
        self.background.prompts.push(prompt);
        self.background.ask_player = true;
    }

    /// Whether this launcher runs without its window.
    pub(crate) fn windowless(&self, cx: &App) -> bool {
        is_windowless(cx)
    }

    /// Closes the window once the current update is done, as its X would.
    pub(crate) fn close_window_later(&self, cx: &mut App) {
        cx.defer(close_windows);
    }

    /// A message while windowless: a question for the player brings the window back. The jar
    /// prompt is asked in the window, so it waits for it; a sheet's question is kept as usual.
    pub(crate) fn hold_for_window(&mut self, msg: Msg, cx: &App) -> Option<Msg> {
        if !is_windowless(cx) {
            return Some(msg);
        }
        match msg {
            Msg::JarConsent { .. } => {
                self.hold_prompt(msg);
                None
            }
            Msg::ConfirmUnreviewed(..)
            | Msg::SwitchQuestion(..)
            | Msg::ProviderSwitchQuestion(..)
            | Msg::ProviderChoice(..)
            | Msg::PublisherChangeQuestion(..) => {
                self.background.ask_player = true;
                Some(msg)
            }
            msg => Some(msg),
        }
    }

    /// Each tick without a window: show it again when asked, or quit once nothing needs the
    /// launcher. The update the player asked for goes in then, without a new window.
    pub(crate) fn tick_windowless(&mut self, cx: &mut Context<Self>) {
        if !is_windowless(cx) {
            return;
        }
        let request = take_request(&backend::data_dir(), std::process::id());
        let ask = self.background.ask_player
            && self
                .background
                .retry_at
                .is_none_or(|at| Instant::now() >= at);
        if request.is_some() || ask {
            let launcher = cx.entity();
            cx.defer(move |cx| reopen(launcher, request, cx));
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
    if let Err(error) = std::fs::write(marker(), std::process::id().to_string()) {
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
    reopen(launcher, None, cx);
}

/// Opens a window for `launcher`, then answers `request` (a second start's token). A window that
/// doesn't open leaves the launcher as it was; the second start then opens its own.
fn reopen(launcher: Entity<Launcher>, request: Option<String>, cx: &mut App) {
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
    let _ = std::fs::remove_file(marker());
    if let Some(token) = request {
        let _ = std::fs::write(answer_in(&backend::data_dir(), std::process::id()), token);
    }
    cx.activate(true);
    // Asked here, in the window just opened: sent back through the pump's channel, a prompt could
    // arrive after the window closed again and be held once more.
    launcher.update(cx, |launcher, cx| {
        launcher.background.ask_player = false;
        launcher.background.retry_at = None;
        for prompt in std::mem::take(&mut launcher.background.prompts) {
            launcher.on_session_message(prompt, launcher.window, cx);
        }
    });
}

/// A second start's request to the launcher `pid`, taken: its token.
fn take_request(data: &Path, pid: u32) -> Option<String> {
    let request = request_in(data, pid);
    let token = std::fs::read_to_string(&request).ok()?;
    std::fs::remove_file(&request).ok()?;
    Some(token)
}

/// At a start, before any window: a launcher of this data folder running without its window is
/// asked to show it, and this start ends once that window is up. False when there is none, or
/// none answers in time (then this start opens its own launcher).
pub(crate) fn hand_over_to_windowless() -> bool {
    let token = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    );
    hand_over_in(
        &backend::data_dir(),
        &token,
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
        if ask_to_show(data, pid, token, waits) {
            return true;
        }
    }
    false
}

/// Asks the windowless launcher `pid` to show its window: true once it says the window is up.
fn ask_to_show(
    data: &Path,
    pid: u32,
    token: &str,
    (take_wait, show_wait): (Duration, Duration),
) -> bool {
    let (request, answer) = (request_in(data, pid), answer_in(data, pid));
    if std::fs::write(&request, token).is_err() {
        return false;
    }
    let started = Instant::now();
    loop {
        if std::fs::read_to_string(&answer).is_ok_and(|said| said == token) {
            let _ = std::fs::remove_file(&answer);
            return true;
        }
        let taken = !request.exists();
        if started.elapsed()
            > if taken {
                take_wait + show_wait
            } else {
                take_wait
            }
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    // No answer: take the request back, unless another start's replaced it.
    if std::fs::read_to_string(&request).is_ok_and(|left| left == token) {
        let _ = std::fs::remove_file(&request);
    }
    false
}

#[cfg(test)]
mod tests;
