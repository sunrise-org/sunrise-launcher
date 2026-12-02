//! The games running now. Each plays one profile, with the account it was started with, so
//! several can run at once: the same account in two profiles, or two accounts. A profile runs
//! one game at a time (two in one folder would share its worlds and settings), and one Play
//! starts at a time; once a game is up, another profile's Play is free again.
use super::*;
use std::collections::VecDeque;

/// A game the launcher started and watches.
pub(crate) struct Game {
    /// The number its lines and its end come with (`Job::Client`).
    pub(crate) id: u64,
    pub(crate) running: Running,
    /// The folder it keeps its settings in: its profile's (or a modpack's).
    pub(crate) home: Option<std::path::PathBuf>,
    /// The profile it plays and when it started: its play time grows on exit.
    pub(crate) run: Option<(instances::Instance, Instant)>,
    /// When it started, to tell its crash report from older ones.
    pub(crate) started: Option<std::time::SystemTime>,
    /// What the run printed: the preparation before it started, then the game's own output.
    pub(crate) log: VecDeque<String>,
}

impl Launcher {
    /// A number for the next game to start, for its process to send with its lines and end.
    pub(crate) fn next_game_id(&mut self) -> u64 {
        self.next_game += 1;
        self.next_game
    }

    /// Starts keeping a game that just started: it takes the start's log and time with it.
    pub(crate) fn add_game(
        &mut self,
        id: u64,
        running: Running,
        home: Option<std::path::PathBuf>,
        run: Option<(instances::Instance, Instant)>,
    ) {
        let log = std::mem::take(&mut self.prepare_log);
        self.games.push(Game {
            id,
            running,
            home,
            run,
            started: self.client_started.take(),
            log,
        });
    }

    /// The game with `id`, taken off the list (it ended).
    pub(crate) fn take_game(&mut self, id: u64) -> Option<Game> {
        let at = self.games.iter().position(|g| g.id == id)?;
        Some(self.games.remove(at))
    }

    /// Whether any game runs: what waits for all of them (moving the data folder, an update).
    pub(crate) fn any_game(&self) -> bool {
        !self.games.is_empty()
    }

    /// The game running in the profile folder `home`, if one is.
    pub(crate) fn game_in(&self, home: &std::path::Path) -> Option<&Game> {
        self.games.iter().find(|g| g.home.as_deref() == Some(home))
    }

    /// The selected profile's running game: what its Play, Stop and locks are about.
    pub(crate) fn selected_game(&self) -> Option<&Game> {
        let home = &self.selected_instance()?.home;
        self.game_in(home)
    }

    /// Whether the selected profile's game is running.
    pub(crate) fn selected_running(&self) -> bool {
        self.selected_game().is_some()
    }

    /// The lines of this session's run of the profile at `home`: its running game's, else the
    /// last run's (a start under way, or a game that ended) when it was this profile's.
    pub(crate) fn run_log(&self, home: &std::path::Path) -> Option<&VecDeque<String>> {
        if let Some(game) = self.game_in(home) {
            return Some(&game.log);
        }
        (!self.prepare_log.is_empty() && self.log_home.as_deref().is_none_or(|run| run == home))
            .then_some(&self.prepare_log)
    }
}
