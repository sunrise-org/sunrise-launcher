//! A second start asking a windowless launcher (the owner) for its window: each step on either side, publish, withdraw, commit, settle, decline, revoke or retire, is taken under one lock file.
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The lock every step takes, never removed.
const LOCK: &str = "launcher-hand-over.lock";
/// Followed by an owner's ID: it takes requests.
const MARKER: &str = "launcher-windowless-";
/// Followed by an owner's ID: locked by that owner as long as its process runs, whatever its process ID becomes later.
const ALIVE: &str = "launcher-alive-";
/// Followed by an owner's ID: it is opening its window, and answers requests that arrive meanwhile once it's up.
const OPENING: &str = "launcher-opening-";
/// Followed by the owner's ID, `-` and a start's token: that start's pending request.
const SHOW: &str = "launcher-show-window-";
/// After a request's name: the owner committed to opening its window for it.
const COMMITTED: &str = ".committed";
/// After a request's name: the owner's window is up.
const SHOWN: &str = ".done";

/// A second start's waits, in polls: for its request to be committed to, then for the window to be up.
#[derive(Clone, Copy)]
pub(super) struct Waits {
    pub(super) take: u32,
    pub(super) show: u32,
}

/// Holds the hand-over lock until dropped.
fn lock(data: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join(LOCK))?;
    file.lock()?;
    Ok(file)
}

fn marker(data: &Path, owner: &str) -> PathBuf {
    data.join(format!("{MARKER}{owner}"))
}

fn opening(data: &Path, owner: &str) -> PathBuf {
    data.join(format!("{OPENING}{owner}"))
}

fn alive_file(data: &Path, owner: &str) -> PathBuf {
    data.join(format!("{ALIVE}{owner}"))
}

/// The start of the names of requests to `owner`.
fn requests_for(owner: &str) -> String {
    format!("{SHOW}{owner}-")
}

/// The names of `owner`'s requests that end in `state` (`""`: pending).
fn requests_in(data: &Path, owner: &str, state: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(data) else {
        return Vec::new();
    };
    let prefix = requests_for(owner);
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix))
        .filter(|name| match state {
            "" => !name.ends_with(COMMITTED) && !name.ends_with(SHOWN),
            state => name.ends_with(state),
        })
        .collect()
}

/// Whether `owner`'s process still runs: its alive file is locked. A process given its process ID later doesn't hold that lock.
fn owner_alive(data: &Path, owner: &str) -> bool {
    // Writable: on NFS and CIFS an exclusive lock is an fcntl lock, which needs a file open for writing.
    match OpenOptions::new().write(true).open(alive_file(data, owner)) {
        Ok(file) => running(file.try_lock()),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}

/// What taking an owner's alive lock says: free is an ended owner; held, or an error (an NFS lock daemon's hiccup), a running one, whose files [`ask`] then leaves alone.
fn running(lock: Result<(), fs::TryLockError>) -> bool {
    !matches!(lock, Ok(()))
}

/// Marks owner `owner` as taking requests; `alive` keeps its alive file locked from the first mark until the process ends.
pub(super) fn mark(data: &Path, owner: &str, alive: &mut Option<File>) -> io::Result<()> {
    let _lock = lock(data)?;
    if alive.is_none() {
        let file = File::create(alive_file(data, owner))?;
        file.try_lock().map_err(io::Error::other)?;
        *alive = Some(file);
    }
    File::create(marker(data, owner)).map(drop)
}

/// Whether a request to `owner` is pending: a hint for its tick, which [`commit`] or [`retire`] settles under the lock.
pub(super) fn has_pending(data: &Path, owner: &str) -> bool {
    !requests_in(data, owner, "").is_empty()
}

/// Renames each of `requests` from `from` to `to` (a state's suffix), and says which went.
fn move_requests(data: &Path, requests: Vec<String>, from: &str, to: &str) -> Vec<String> {
    requests
        .into_iter()
        .filter(|request| {
            let path = |state: &str| data.join(format!("{request}{state}"));
            fs::rename(path(from), path(to)).is_ok()
        })
        .collect()
}

/// The owner is about to open its window: it commits to the pending requests and stays marked, so a start meanwhile joins in ([`settle`] or [`decline`] ends it).
pub(super) fn commit(data: &Path, owner: &str) -> Vec<String> {
    let Ok(_lock) = lock(data) else {
        return Vec::new();
    };
    let _ = File::create(opening(data, owner));
    move_requests(data, requests_in(data, owner, ""), "", COMMITTED)
}

/// The owner's window is up: answers the `committed` requests their starts haven't revoked and those that came meanwhile, then stops taking requests, and says how many it answered.
/// With none answered and only requests having asked for the window (`requests_only`), it keeps taking them: it goes back to running without the window.
pub(super) fn settle(
    data: &Path,
    owner: &str,
    committed: Vec<String>,
    requests_only: bool,
) -> usize {
    let Ok(_lock) = lock(data) else {
        return 0;
    };
    let _ = fs::remove_file(opening(data, owner));
    let answered = move_requests(data, committed, COMMITTED, SHOWN).len()
        + move_requests(data, requests_in(data, owner, ""), "", SHOWN).len();
    if answered > 0 || !requests_only {
        let _ = fs::remove_file(marker(data, owner));
    }
    answered
}

/// The owner's window didn't open: the `committed` requests are declined (their starts open their own launchers); it stays marked, still reachable.
pub(super) fn decline(data: &Path, owner: &str, committed: &[String]) {
    let Ok(_lock) = lock(data) else {
        return;
    };
    let _ = fs::remove_file(opening(data, owner));
    for request in committed {
        let _ = fs::remove_file(data.join(format!("{request}{COMMITTED}")));
    }
}

/// The owner would quit: false while a request is pending (it opens its window instead), else its marker goes and no start can ask it any more.
pub(super) fn retire(data: &Path, owner: &str) -> bool {
    let Ok(_lock) = lock(data) else {
        return true;
    };
    if !requests_in(data, owner, "").is_empty() {
        return false;
    }
    let _ = fs::remove_file(marker(data, owner));
    true
}

/// The owner quits: its marker goes, the requests it hadn't answered are declined, and its answers no start took and its alive file are removed.
pub(super) fn leave(data: &Path, owner: &str) {
    let Ok(_lock) = lock(data) else {
        return;
    };
    let _ = fs::remove_file(marker(data, owner));
    for request in requests_in(data, owner, "")
        .into_iter()
        .chain(requests_in(data, owner, COMMITTED))
        .chain(requests_in(data, owner, SHOWN))
    {
        let _ = fs::remove_file(data.join(request));
    }
    let _ = fs::remove_file(opening(data, owner));
    let _ = fs::remove_file(alive_file(data, owner));
}

/// A start's request to an owner.
pub(super) struct Request {
    owner: String,
    name: String,
}

impl Request {
    fn path(&self, data: &Path, state: &str) -> PathBuf {
        data.join(format!("{}{state}", self.name))
    }

    /// Whether the owner answered it.
    #[cfg(test)]
    pub(super) fn answered(&self, data: &Path) -> bool {
        self.path(data, SHOWN).exists()
    }

    /// Whether any of its files is left, in whatever state.
    #[cfg(test)]
    pub(super) fn left(&self, data: &Path) -> bool {
        ["", COMMITTED, SHOWN]
            .iter()
            .any(|state| self.path(data, state).exists())
    }
}

/// Under the lock: publishes a request with `token` to the first running owner not in `skip`, removing the marker of each owner whose process has ended.
pub(super) fn ask(data: &Path, token: &str, skip: &[String]) -> Option<Request> {
    let _lock = lock(data).ok()?;
    let mut owners: Vec<String> = fs::read_dir(data)
        .ok()?
        .flatten()
        .filter_map(|entry| Some(entry.file_name().to_str()?.strip_prefix(MARKER)?.to_owned()))
        .collect();
    owners.sort();
    for owner in owners {
        if skip.contains(&owner) {
            continue;
        }
        if !owner_alive(data, &owner) {
            let _ = fs::remove_file(marker(data, &owner));
            let _ = fs::remove_file(opening(data, &owner));
            let _ = fs::remove_file(alive_file(data, &owner));
            continue;
        }
        let name = format!("{}{token}", requests_for(&owner));
        File::create(data.join(&name)).ok()?;
        return Some(Request { owner, name });
    }
    None
}

/// How a request ended.
#[derive(Debug, PartialEq)]
pub(super) enum Outcome {
    /// The owner's window is up.
    Shown,
    /// Withdrawn before the owner committed to it: it doesn't answer, another owner may.
    Unanswered,
    /// Declined, revoked or its owner ended: this start opens its own launcher.
    Declined,
}

/// Waits for `request`'s end, each look under the lock; `pause` runs before each.
pub(super) fn wait(
    data: &Path,
    request: &Request,
    waits: Waits,
    pause: &mut impl FnMut(),
) -> Outcome {
    let mut committed_at = None;
    for poll in 0.. {
        pause();
        let Ok(_lock) = lock(data) else {
            return Outcome::Declined;
        };
        if fs::remove_file(request.path(data, SHOWN)).is_ok() {
            return Outcome::Shown;
        }
        let alive = owner_alive(data, &request.owner);
        let committed = request.path(data, COMMITTED);
        if committed.exists() {
            let since = *committed_at.get_or_insert(poll);
            if alive && poll - since < waits.show {
                continue;
            }
            // Revoked: once the owner's window is up it finds this gone, and closes the window if nothing else asked for it.
            let _ = fs::remove_file(committed);
            return Outcome::Declined;
        }
        let pending = request.path(data, "");
        if !pending.exists() {
            return Outcome::Declined;
        }
        // An owner opening its window answers this too once it's up: waited for as for a committed request.
        let joined = opening(data, &request.owner).exists();
        if alive && (poll < waits.take || joined && poll < waits.take + waits.show) {
            continue;
        }
        let _ = fs::remove_file(pending);
        return if alive {
            Outcome::Unanswered
        } else {
            Outcome::Declined
        };
    }
    Outcome::Declined
}

/// A start's whole hand-over: asks each running owner in turn until one answers. True once a window is up.
pub(super) fn hand_over_in(
    data: &Path,
    token: &str,
    waits: Waits,
    pause: &mut impl FnMut(),
) -> bool {
    let mut asked = Vec::new();
    while let Some(request) = ask(data, token, &asked) {
        match wait(data, &request, waits, pause) {
            Outcome::Shown => return true,
            Outcome::Unanswered => asked.push(request.owner),
            Outcome::Declined => return false,
        }
    }
    false
}

/// Whether `owner` takes requests.
#[cfg(test)]
pub(super) fn is_marked(data: &Path, owner: &str) -> bool {
    marker(data, owner).exists()
}

/// The hand-over files left for `owner`: its marker, alive file and requests.
#[cfg(test)]
pub(super) fn files_of(data: &Path, owner: &str) -> Vec<String> {
    fs::read_dir(data)
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.contains(owner))
        .collect()
}

#[cfg(test)]
mod tests;
