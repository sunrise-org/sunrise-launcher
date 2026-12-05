//! The launcher without a window while a game it started runs, as Prism Launcher does: the game keeps its Stop button, log and renewed sign-in.
//! A second start (or the Dock on macOS) brings the window back, and so does a question only the player can answer.
//! Once the game has ended and its play is recorded, the launcher quits as the closed window asked, installing an update the player asked for.
use super::*;
use gpui::Entity;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The app's launcher, from its first window on, and whether it runs without one.
struct Main {
    launcher: Entity<Launcher>,
    windowless: bool,
    /// It has run without its window, so a second start may know its ID: from then on it answers requests, window up or not.
    answers: bool,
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

/// In the data folder, followed by a launcher's ID (see [`own_id`]): that launcher runs without its window.
const MARKER: &str = "launcher-windowless-";
/// In the data folder, followed by the windowless launcher's ID and a second start's token: that start's request for the window.
const SHOW: &str = "launcher-show-window-";
/// After a request's name: the launcher's answer, once its window is up.
const SHOWN: &str = ".done";
/// After a file's name while it's written: renamed into place whole, never read half written.
const PART: &str = ".part";
/// How often a second start looks for its answer.
const POLL: Duration = Duration::from_millis(40);
/// A second start's waits: 3 s for its request to be claimed, then 10 s for the window to be up.
const WAITS: Waits = Waits {
    take: 75,
    show: 250,
};
/// How long a launcher whose window didn't open waits before trying again.
const RETRY_WAIT: Duration = Duration::from_secs(5);

/// A second start's waits, in polls: for its request to be claimed, then for the window to be up.
#[derive(Clone, Copy)]
struct Waits {
    take: u32,
    show: u32,
}

fn marker_in(data: &Path, id: &str) -> PathBuf {
    data.join(format!("{MARKER}{id}"))
}

/// The start of the request files' names for the launcher with ID `id`.
fn requests_for(id: &str) -> String {
    format!("{SHOW}{id}-")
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

/// This launcher's ID in file names: its process ID and when it started, so a later process given the same ID is told apart.
fn own_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(unique)
}

/// Writes `path` whole, through a part file renamed into place.
fn publish(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(PART);
    std::fs::write(&part, contents)?;
    std::fs::rename(&part, path)
}

/// Marks this launcher as running without its window; without the marker a second start opens a launcher of its own, still usable.
fn mark() {
    if let Err(error) = publish(&marker_in(&backend::data_dir(), own_id()), "") {
        sunrise_launcher::elog!("Could not mark the launcher as running without a window: {error}");
    }
}

impl Launcher {
    /// Whether the game this launcher started, or is starting, needs it running: it sees the game end, keeps its log and renews its sign-in.
    pub(crate) fn game_needs_launcher(&self) -> bool {
        self.client.is_some() || self.starting_client.is_some() || self.starting_pack.is_some()
    }

    /// Whether closing the window leaves this launcher running: a game needs it, a Play is under way or waiting, or a game that ended is still being recorded.
    fn keeps_running(&self) -> bool {
        self.game_needs_launcher()
            || self.launch_busy()
            || self.finishing_game > 0
            || self.consents.waiting()
            // A Play waiting on a sign-in under way: it plays once that's done.
            || (self.ui.after_sign_in.is_some()
                && !matches!(self.sign_in_state, None | Some(SignInState::Done(_))))
            // An update the player asked for: it goes in once it's there and nothing it would interrupt runs (`restart_launcher_if_ready`).
            || (self.restart_for_launcher_update
                && match self.self_update {
                    SelfUpdate::Downloading(..) | SelfUpdate::Discarding => true,
                    SelfUpdate::Ready(_) => self.launcher_update_wait().is_some(),
                    _ => false,
                })
    }

    /// Whether this launcher runs without its window.
    pub(crate) fn windowless(&self, cx: &App) -> bool {
        is_windowless(cx)
    }

    /// Closes the window once the current update is done, as its X would.
    pub(crate) fn close_window_later(&self, cx: &mut App) {
        cx.defer(close_windows);
    }

    /// A message while windowless: a sheet's question brings the window back (a jar question waits in `consents`, which does too).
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

    /// Each tick: answer second starts' requests, at once with the window up; without it, show it again when asked, or quit once nothing needs the launcher.
    pub(crate) fn tick_background(&mut self, cx: &mut Context<Self>) {
        let Some(windowless) = cx
            .try_global::<Main>()
            .filter(|main| main.answers)
            .map(|main| main.windowless)
        else {
            return;
        };
        let data = backend::data_dir();
        let requests = claim_requests(&data, own_id());
        if !windowless {
            // A start that found the marker before this window came back.
            if !requests.is_empty() {
                answer(&data, &requests);
                cx.activate(true);
            }
            return;
        }
        let ask = (self.background.ask_player || self.consents.waiting())
            && self
                .background
                .retry_at
                .is_none_or(|at| Instant::now() >= at);
        let launcher = cx.entity();
        if !requests.is_empty() || ask {
            cx.defer(move |cx| reopen(launcher, requests, cx));
            return;
        }
        if self.keeps_running() {
            // A start that found this launcher unresponsive took its marker away.
            if !marker_in(&data, own_id()).exists() {
                mark();
            }
            return;
        }
        // Requests published before the marker went are claimed now; a start after that opens its own launcher.
        let requests = retire(&data, own_id());
        if requests.is_empty() {
            cx.defer(crate::shut_down);
        } else {
            cx.defer(move |cx| reopen(launcher, requests, cx));
        }
    }
}

/// The launcher a window was opened for: from then on, closing the window doesn't drop it. A window opened again keeps answering requests.
pub(crate) fn remember(launcher: Entity<Launcher>, cx: &mut App) {
    let answers = cx.try_global::<Main>().is_some_and(|main| main.answers);
    cx.set_global(Main {
        launcher,
        windowless: false,
        answers,
        quitting: false,
    });
}

/// The launcher's window closed, whichever way (its X, the title bar's, Close Window): it quits, unless something still needs it running.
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
    let main = cx.global_mut::<Main>();
    main.windowless = true;
    main.answers = true;
    mark();
}

/// Closes the launcher's window, as its X would: for a close the player asked for while a profile was being deleted.
pub(crate) fn close_windows(cx: &mut App) {
    for window in cx.windows() {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

/// Quit is under way: the windows it closes don't keep the launcher, and none of its files stay.
pub(crate) fn quitting(cx: &mut App) {
    if cx.has_global::<Main>() {
        let main = cx.global_mut::<Main>();
        main.quitting = true;
        main.windowless = false;
    }
    forget_own_files();
}

/// This launcher's files go as it quits (also by the Dock's Quit, which skips [`quitting`]): its marker, and answers no start took.
pub(crate) fn forget_own_files() {
    let data = backend::data_dir();
    let _ = std::fs::remove_file(marker_in(&data, own_id()));
    forget_answers(&data, own_id());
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

/// Opens a window for `launcher`, then answers `requests` and those already published; later ones are answered by [`Launcher::tick_background`]. A window that doesn't open leaves it windowless.
fn reopen(launcher: Entity<Launcher>, mut requests: Vec<String>, cx: &mut App) {
    if let Err(error) = super::window::open(cx, Some(launcher.clone())) {
        sunrise_launcher::elog!("Could not open the launcher's window again: {error}");
        // Still windowless (claimed requests go unanswered, and those starts open their own): marked again, and a question is asked at the next try.
        mark();
        launcher.update(cx, |launcher, _| {
            launcher.background.retry_at = Some(Instant::now() + RETRY_WAIT);
        });
        return;
    }
    if cx.has_global::<Main>() {
        cx.global_mut::<Main>().windowless = false;
    }
    let data = backend::data_dir();
    requests.extend(retire(&data, own_id()));
    answer(&data, &requests);
    cx.activate(true);
    launcher.update(cx, |launcher, cx| {
        launcher.background.ask_player = false;
        launcher.background.retry_at = None;
        launcher.show_consent(cx);
    });
}

/// The launcher with ID `id` stops being windowless: its marker goes first, so no new start asks it, then it claims the requests published before that.
fn retire(data: &Path, id: &str) -> Vec<String> {
    let _ = std::fs::remove_file(marker_in(data, id));
    claim_requests(data, id)
}

/// The requests to launcher `id`, claimed by removing them: each is claimed once, or withdrawn by its start, never both.
fn claim_requests(data: &Path, id: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(data) else {
        return Vec::new();
    };
    let prefix = requests_for(id);
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix) && !name.ends_with(SHOWN) && !name.ends_with(PART))
        .filter(|name| std::fs::remove_file(data.join(name)).is_ok())
        .collect()
}

/// Tells the starts behind `requests` that the window is up.
fn answer(data: &Path, requests: &[String]) {
    for request in requests {
        let _ = publish(&data.join(format!("{request}{SHOWN}")), "");
    }
}

/// Removes launcher `id`'s answers still there: written after their start gave up. Only the launcher that wrote them does.
fn forget_answers(data: &Path, id: &str) {
    let Ok(entries) = std::fs::read_dir(data) else {
        return;
    };
    let prefix = requests_for(id);
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name
            .to_str()
            .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(SHOWN))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// At a start, before any window: a launcher of this data folder without its window is asked to show it, and this start ends once it's up.
/// False when there is none, or none answers in time: then this start opens its own launcher.
pub(crate) fn hand_over_to_windowless() -> bool {
    hand_over_in(
        &backend::data_dir(),
        &unique(),
        backend::process_alive,
        WAITS,
        &mut || std::thread::sleep(POLL),
    )
}

/// `pause` runs before each look for the answer.
fn hand_over_in(
    data: &Path,
    token: &str,
    alive: impl Fn(u32) -> bool,
    waits: Waits,
    pause: &mut impl FnMut(),
) -> bool {
    let Ok(entries) = std::fs::read_dir(data) else {
        return false;
    };
    let owners: Vec<String> = entries
        .flatten()
        .filter_map(|entry| Some(entry.file_name().to_str()?.strip_prefix(MARKER)?.to_owned()))
        .filter(|id| !id.ends_with(PART))
        .collect();
    for owner in owners {
        let Some(pid) = owner.split_once('-').and_then(|(pid, _)| pid.parse().ok()) else {
            continue;
        };
        if pid == std::process::id() {
            continue;
        }
        if !alive(pid) {
            // Left by a launcher that ended without cleaning up (a crash, a kill); the ID names that launcher only, not a later one with its process ID.
            let _ = std::fs::remove_file(marker_in(data, &owner));
            continue;
        }
        if ask_to_show(data, &owner, token, || alive(pid), waits, pause) {
            return true;
        }
    }
    false
}

/// Publishes this start's request to launcher `owner` and waits for its answer: true once its window is up.
/// The launcher answers its requests until it ends, window up or not; withdrawing the request settles a race with its end: this start takes it back, or the launcher claimed it first.
fn ask_to_show(
    data: &Path,
    owner: &str,
    token: &str,
    alive: impl Fn() -> bool,
    waits: Waits,
    pause: &mut impl FnMut(),
) -> bool {
    let request = data.join(format!("{}{token}", requests_for(owner)));
    let answer = data.join(format!("{}{token}{SHOWN}", requests_for(owner)));
    if publish(&request, "").is_err() {
        return false;
    }
    let mut claimed_at = None;
    for poll in 0..=waits.take + waits.show {
        pause();
        if std::fs::remove_file(&answer).is_ok() {
            return true;
        }
        if let Some(at) = claimed_at {
            if poll - at >= waits.show {
                break;
            }
            continue;
        }
        if !request.exists() {
            claimed_at = Some(poll);
            continue;
        }
        if alive() && poll < waits.take {
            continue;
        }
        if std::fs::remove_file(&request).is_ok() {
            // Never claimed: the launcher ended, hangs, or its process ID now belongs to another program.
            let _ = std::fs::remove_file(marker_in(data, owner));
            return false;
        }
        claimed_at = Some(poll);
    }
    // Claimed, but its window didn't come up in time. A late answer is the launcher's to clean up.
    false
}

#[cfg(test)]
mod tests;
