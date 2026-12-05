//! The launcher kept without its window while its game runs (Stop, log, sign-in), until a second start, the Dock or a question brings it back, or the game is recorded and it quits.
use super::*;
use gpui::Entity;
use hand_over::Waits;
use std::time::{Duration, Instant};

mod hand_over;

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
    /// The window came back only for the player to let in the update their close was to install: how that close installs it.
    close_to_finish: Option<CloseToFinish>,
}

/// A close the player made, waiting for its update: the tick's `allowed`, and its installer.
#[derive(Clone, Copy)]
struct CloseToFinish {
    allowed: bool,
    install: Installer,
}

/// Starts the installer for a staged update, with a restart or not: [`install_on_quit`], or a test's stand-in.
pub(crate) type Installer = fn(bool);

/// Installs the staged update as the launcher quits; a failure is logged, and the next start checks again.
pub(crate) fn install_on_quit(restart: bool) {
    if let Err(error) = sunrise_launcher::update_handoff::start_now(restart) {
        sunrise_launcher::elog!("Could not install the launcher update on quit: {error}");
    }
}

/// How often a second start looks for its answer.
const POLL: Duration = Duration::from_millis(40);
/// A second start's waits: 3 s for the launcher to commit to its request, then 10 s for the window to be up.
const WAITS: Waits = Waits {
    take: 75,
    show: 250,
};
/// How long a launcher whose window didn't open waits before trying again.
const RETRY_WAIT: Duration = Duration::from_secs(5);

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

/// This launcher's ID in the hand-over's file names.
fn own_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(unique)
}

/// Marks this launcher as taking second starts' requests; without the mark a second start opens a launcher of its own, still usable.
fn mark() {
    static ALIVE: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
    let mut alive = ALIVE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(error) = hand_over::mark(&backend::data_dir(), own_id(), &mut alive) {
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
            // An update the player asked for: it goes in as the launcher quits, once it's there and nothing it would interrupt runs.
            || (self.restart_for_launcher_update
                && match self.self_update {
                    SelfUpdate::Downloading(..) | SelfUpdate::Discarding => true,
                    SelfUpdate::Ready(_) => self.update_work_wait().is_some(),
                    _ => false,
                })
    }

    /// Whether the player asked for an update that's there, to go in as the launcher quits.
    fn update_armed(&self) -> bool {
        self.restart_for_launcher_update && matches!(self.self_update, SelfUpdate::Ready(_))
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

    /// Each tick without a window: show it again when asked, or quit once nothing needs the launcher and no request is pending.
    pub(crate) fn tick_windowless(
        &mut self,
        allowed: bool,
        install: Installer,
        cx: &mut Context<Self>,
    ) {
        if !is_windowless(cx) {
            return;
        }
        let data = backend::data_dir();
        let may_retry = self
            .background
            .retry_at
            .is_none_or(|at| Instant::now() >= at);
        let ask = (self.background.ask_player || self.consents.waiting()) && may_retry;
        let launcher = cx.entity();
        if ask || hand_over::has_pending(&data, own_id()) {
            cx.defer(move |cx| reopen(launcher, !ask, cx));
        } else if !self.keeps_running() {
            if self.update_waits_on_player() && self.update_armed() {
                // The player's answer lets the update in: the window comes back to ask (after a failed open, once the retry delay ends), still finishing this close.
                self.background.close_to_finish = Some(CloseToFinish { allowed, install });
                if may_retry {
                    cx.defer(move |cx| reopen(launcher, false, cx));
                }
            } else if hand_over::retire(&data, own_id()) {
                cx.defer(move |cx| {
                    launcher.update(cx, |l, cx| l.quit_windowless(allowed, install, cx))
                });
            } else {
                // A request came before the marker went: it's answered instead.
                cx.defer(move |cx| reopen(launcher, true, cx));
            }
        }
    }

    /// Quits without a window, installing an update the player asked for through the gate a visible launcher's restart waits on, without a restart.
    fn quit_windowless(&mut self, allowed: bool, install: Installer, cx: &mut Context<Self>) {
        self.try_restart_launcher(allowed, cx, |_| {
            install(false);
            Ok(())
        });
        crate::shut_down(cx);
    }

    /// Whether the window is back only to finish the player's close: once its update can go in, it installs without a restart and the launcher quits.
    pub(crate) fn finishes_close(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(close) = self.background.close_to_finish else {
            return false;
        };
        if !self.update_armed() {
            // The player withdrew the update, or it failed: the window is theirs again.
            self.background.close_to_finish = None;
            return false;
        }
        self.try_restart_launcher(close.allowed, cx, |cx| {
            (close.install)(false);
            crate::shut_down(cx);
            Ok(())
        });
        true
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
    let (keeps_running, close) =
        launcher.read_with(cx, |l, _| (l.keeps_running(), l.background.close_to_finish));
    if !keeps_running {
        // Closed again before its update went in: that update goes in now if it can, as the first close would have.
        return match close {
            Some(close) => launcher.update(cx, |l, cx| {
                l.quit_windowless(close.allowed, close.install, cx)
            }),
            None => crate::shut_down(cx),
        };
    }
    cx.global_mut::<Main>().windowless = true;
    mark();
}

/// Closes the launcher's window, as its X would: for a close the player asked for while a profile was being deleted.
pub(crate) fn close_windows(cx: &mut App) {
    for window in cx.windows() {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

/// Quit is under way: the windows it closes don't keep the launcher, and none of its hand-over files stay.
pub(crate) fn quitting(cx: &mut App) {
    if cx.has_global::<Main>() {
        let main = cx.global_mut::<Main>();
        main.quitting = true;
        main.windowless = false;
    }
    forget_own_files();
}

/// This launcher quits (also by the Dock's Quit, which skips [`quitting`]): requests it hadn't answered are declined, and its files go.
pub(crate) fn forget_own_files() {
    hand_over::leave(&backend::data_dir(), own_id());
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
    reopen(launcher, false, cx);
}

/// Opens a window for `launcher`, staying reachable meanwhile: committed to the pending requests and those arriving, answered once it's up; if only they asked (`requests_only`) and all were revoked, it closes again.
fn reopen(launcher: Entity<Launcher>, requests_only: bool, cx: &mut App) {
    reopen_with(launcher, requests_only, super::window::open, cx);
}

/// [`reopen`], opening the window with `open`.
fn reopen_with(
    launcher: Entity<Launcher>,
    requests_only: bool,
    open: impl FnOnce(&mut App, Option<Entity<Launcher>>) -> gpui::Result<()>,
    cx: &mut App,
) {
    let data = backend::data_dir();
    let committed = hand_over::commit(&data, own_id());
    if let Err(error) = open(cx, Some(launcher.clone())) {
        sunrise_launcher::elog!("Could not open the launcher's window again: {error}");
        // Still windowless and marked: those starts open their own launchers, and a question is asked at the next try.
        hand_over::decline(&data, own_id(), &committed);
        launcher.update(cx, |launcher, _| {
            launcher.background.retry_at = Some(Instant::now() + RETRY_WAIT);
        });
        return;
    }
    if hand_over::settle(&data, own_id(), committed, requests_only) == 0 && requests_only {
        // Each start opened its own launcher: back to running without a window, still marked (so the close doesn't quit), and its tick decides whether to quit, installing an asked-for update.
        if cx.has_global::<Main>() {
            cx.global_mut::<Main>().windowless = true;
        }
        return close_windows(cx);
    }
    cx.activate(true);
    launcher.update(cx, |launcher, cx| {
        launcher.background.ask_player = false;
        launcher.background.retry_at = None;
        launcher.show_consent(cx);
    });
}

/// At a start: asks a windowless launcher of this data folder to show its window, true once it's up; false (none, or no answer) opens this start's own.
pub(crate) fn hand_over_to_windowless() -> bool {
    hand_over::hand_over_in(&backend::data_dir(), &unique(), WAITS, &mut || {
        std::thread::sleep(POLL)
    })
}

#[cfg(test)]
mod tests;
