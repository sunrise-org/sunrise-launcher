//! The move as one journaled transaction under the game folder's gate, resumable and undoable.
use super::pinned::Pinned;
use super::*;

/// The journal format this launcher writes and reads.
const VERSION: u32 = 1;

/// What [`MOVING`] holds: the entries to move and the folders they move into, by file number.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    entries: Vec<PathBuf>,
    instances: u64,
    home: u64,
}

impl Journal {
    /// The unfinished move's inventory; `None` without one or for an earlier build's empty mark.
    fn read(root: &Path) -> Result<Option<Self>, MoveRefused> {
        let path = root.join(MOVING);
        let invalid = |path: PathBuf| MoveRefused::Io(path, std::io::ErrorKind::InvalidData.into());
        let Some(bytes) = read_plain(root, &path)? else {
            return Ok(None);
        };
        if bytes.is_empty() {
            return Ok(None);
        }
        let journal: Self = serde_json::from_slice(&bytes).map_err(|_| invalid(path.clone()))?;
        let valid = journal.entries.iter().all(|entry| valid_entry(entry));
        if journal.version != VERSION || !valid {
            return Err(invalid(path));
        }
        Ok(Some(journal))
    }

    fn write(&self, root: &Path) -> Result<(), MoveRefused> {
        let path = root.join(MOVING);
        let bytes =
            serde_json::to_vec(self).map_err(|e| MoveRefused::Io(path.clone(), e.into()))?;
        durable::replace(root, &path, &bytes).map_err(|e| MoveRefused::Io(path, e))
    }

    fn browser(&self) -> bool {
        self.entries.iter().any(|entry| in_browser(entry))
    }
}

/// [`MOVING`]'s bytes, never through a link, or `None` without one.
fn read_plain(root: &Path, path: &Path) -> Result<Option<Vec<u8>>, MoveRefused> {
    use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
    use std::io::Read;
    let io = |e| MoveRefused::Io(path.to_owned(), e);
    let dir = cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority()).map_err(io)?;
    let mut options = cap_std::fs::OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let mut file = match dir.open_with(MOVING, &options) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    if !file.metadata().map_err(io)?.is_file() {
        return Err(MoveRefused::NotFolder(path.to_owned()));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(io)?;
    Ok(Some(bytes))
}

/// An entry the move can make: one name in the game folder, or one in its `mod-browser`.
fn valid_entry(entry: &Path) -> bool {
    use std::path::Component::Normal;
    let parts: Vec<_> = entry.components().collect();
    match parts.as_slice() {
        [Normal(_)] => true,
        [Normal(browser), Normal(_)] => same_name(browser, BROWSER),
        _ => false,
    }
}

pub(super) fn in_browser(entry: &Path) -> bool {
    entry.components().count() > 1
}

/// [`migrate_default_home`] for one game folder: the entries that moved. Safe to run again.
pub(crate) fn migrate_default_home_in(
    game_home: &Path,
    data: &Path,
    kept: &[&Path],
) -> Result<Vec<PathBuf>, MoveRefused> {
    let at = |path: &Path| {
        let path = path.to_owned();
        move |e| MoveRefused::Io(path, e)
    };
    if finished(game_home) {
        preflight::check_layout(game_home)?;
        return Ok(Vec::new());
    }
    fs::create_dir_all(game_home).map_err(at(game_home))?;
    let root = game_home.canonicalize().map_err(at(game_home))?;
    let kept: Vec<PathBuf> = kept.iter().filter_map(|p| p.canonicalize().ok()).collect();
    // A game folder that is also the launcher's own can't be told apart: it stays the profile.
    if kept.contains(&root) {
        return Ok(Vec::new());
    }
    if finish_empty(&root, &kept)? {
        return Ok(Vec::new());
    }
    let profile = ManagedProfile::open_for_move(&root, data)
        .map_err(|refused| MoveRefused::Profile(refused.into()))?;
    if profile
        .has_pending_bootstrap()
        .map_err(MoveRefused::Profile)?
    {
        return Err(MoveRefused::Preparing);
    }
    profile.active().map_err(MoveRefused::Profile)?;
    let _inputs = profile.lock_inputs().map_err(MoveRefused::Profile)?;
    let _references =
        ReferencePublication::begin_at(data, &root, &root).map_err(MoveRefused::Profile)?;
    let _home_gate = lifecycle::gate_path(&root, OWN, DEFAULT.as_ref())
        .and_then(|gate| NameGate::open(&gate))
        .map_err(MoveRefused::Profile)?;
    let worlds = preflight::claim_worlds(&[&root, &root.join(OWN).join(DEFAULT)])?;
    let journal = match Journal::read(&root)? {
        Some(journal) => journal,
        None => match start(&root, &kept, moving(&root))? {
            Some(journal) => journal,
            None => return Ok(Vec::new()),
        },
    };
    run(&root, game_home, data, &journal, worlds)
}

/// Records a game folder with nothing to move as moved, under its gate; whether it was so.
fn finish_empty(root: &Path, kept: &[PathBuf]) -> Result<bool, MoveRefused> {
    let empty = |root: &Path| -> Result<bool, MoveRefused> {
        let entries = profile_entries(root, kept).map_err(|e| MoveRefused::Io(root.into(), e))?;
        Ok(!moving(root) && entries.is_empty())
    };
    if !empty(root)? {
        return Ok(false);
    }
    let _gate = NameGate::open(&root.join(GATE)).map_err(MoveRefused::Profile)?;
    // Alone, as the move takes it: a writer still in the game folder may add what moves.
    let _home_gate = lifecycle::gate_path(root, OWN, DEFAULT.as_ref())
        .and_then(|gate| NameGate::open(&gate))
        .map_err(MoveRefused::Profile)?;
    if !empty(root)? {
        return Ok(false);
    }
    preflight::check_layout(root)?;
    finish(root)?;
    Ok(true)
}

/// Checks a new move and records its inventory, or `None` when another process finished it.
fn start(root: &Path, kept: &[PathBuf], legacy: bool) -> Result<Option<Journal>, MoveRefused> {
    let entries = profile_entries(root, kept).map_err(|e| MoveRefused::Io(root.into(), e))?;
    if fs::symlink_metadata(root.join(MOVED)).is_ok() || entries.is_empty() {
        preflight::check_layout(root)?;
        finish(root)?;
        return Ok(None);
    }
    // After an earlier build's empty mark some entries are already across: each is checked as it moves.
    match legacy {
        true => preflight::check_entries(root, &entries)?,
        false => preflight::check_destination(root, &entries)?,
    }
    let pinned = Pinned::open(root, true, false)?;
    let journal = Journal {
        version: VERSION,
        entries,
        instances: pinned.instances.entry()?,
        home: pinned.home.entry()?,
    };
    journal.write(root)?;
    Ok(Some(journal))
}

/// Moves what is left of the inventory, follows the saved paths and records the move as done.
fn run(
    root: &Path,
    game_home: &Path,
    data: &Path,
    journal: &Journal,
    worlds: Vec<fs::File>,
) -> Result<Vec<PathBuf>, MoveRefused> {
    let mut pinned = Pinned::open(root, false, journal.browser())?;
    if pinned.instances.entry()? != journal.instances {
        return Err(MoveRefused::Changed(pinned.instances.path.clone()));
    }
    if pinned.home.entry()? != journal.home {
        return Err(MoveRefused::Changed(pinned.home.path.clone()));
    }
    // On Windows a file open inside a folder stops the folder from moving.
    #[cfg(windows)]
    drop(worlds);
    let mut pending = Vec::new();
    for entry in &journal.entries {
        match pinned.where_is(entry)? {
            (true, true) => return Err(MoveRefused::Occupied(pinned.home.path.join(entry))),
            (true, false) => pending.push(entry.clone()),
            (false, true) => (),
            (false, false) => return Err(MoveRefused::Lost(root.join(entry))),
        }
    }
    for entry in &pending {
        if let Err(error) = pinned.move_entry(entry, false) {
            return Err(roll_back(root, pinned, journal, root.join(entry), error));
        }
    }
    pinned.sync()?;
    #[cfg(not(windows))]
    drop(worlds);
    saved_paths::follow_saved_paths(data, game_home, &journal.entries)?;
    pinned.in_place()?;
    finish(root)?;
    // Only now: until the move is recorded, a later start looks for its entries there.
    pinned.release_browser();
    for entry in &pending {
        crate::launcher_log::line(format!(
            "Sunrise: moved {} into the Sunrise profile's folder",
            entry.display()
        ));
    }
    Ok(pending)
}

/// Tries to put back every moved entry; any it can't leaves the inventory, and writes blocked.
fn roll_back(
    root: &Path,
    pinned: Pinned,
    journal: &Journal,
    failed: PathBuf,
    error: std::io::Error,
) -> MoveRefused {
    let failed = MoveRefused::Io(failed, error);
    let mut stranded = Vec::new();
    for entry in journal.entries.iter().rev() {
        // Only an entry back in the game folder alone is as the move found it.
        let back = match pinned.where_is(entry) {
            Ok((false, true)) => pinned.move_entry(entry, true).is_ok(),
            Ok((true, false)) => true,
            _ => false,
        };
        if !back {
            stranded.push(entry.clone());
        }
    }
    if pinned.sync().is_err() || !stranded.is_empty() {
        return MoveRefused::Stranded(Box::new(failed), stranded);
    }
    let home = pinned.home.path.clone();
    drop(pinned);
    if fs::remove_file(root.join(MOVING))
        .and_then(|()| durable::sync_dir(root))
        .is_err()
    {
        return MoveRefused::Stranded(Box::new(failed), Vec::new());
    }
    // Only once the journal is gone: until then a later start resumes into these folders.
    let _ = fs::remove_dir(home.join(BROWSER));
    let _ = fs::remove_dir(&home);
    failed
}

/// Puts an imported old-layout game folder copy into the new layout, its saved paths into `joined`.
pub(crate) fn arrange_default_home(
    game: &Path,
    launcher: &Path,
    joined: &Path,
) -> Result<(), MoveRefused> {
    let at = |e| MoveRefused::Io(game.to_owned(), e);
    let root = game.canonicalize().map_err(at)?;
    let entries = profile_entries(&root, &[]).map_err(at)?;
    if entries.is_empty() {
        return Ok(());
    }
    preflight::check_destination(&root, &entries)?;
    let browser = entries.iter().any(|entry| in_browser(entry));
    let mut pinned = Pinned::open(&root, true, browser)?;
    for entry in &entries {
        pinned
            .move_entry(entry, false)
            .map_err(|e| MoveRefused::Io(root.join(entry), e))?;
    }
    pinned.release_browser();
    saved_paths::follow_saved_paths(launcher, joined, &entries)
}

/// Writes [`MOVED`] before removing [`MOVING`], so a crash between them still reads as moved.
fn finish(root: &Path) -> Result<(), MoveRefused> {
    let io = |e| MoveRefused::Io(root.to_owned(), e);
    #[cfg(test)]
    fail_if_injected(&root.join(MOVED)).map_err(io)?;
    durable::replace(root, &root.join(MOVED), b"").map_err(io)?;
    match fs::remove_file(root.join(MOVING)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => durable::sync_dir(root).map_err(io),
    }
}

#[cfg(test)]
static INJECTED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Makes the next move of `path` (or the finishing mark, at `.default-profile-moved`) fail once.
#[cfg(test)]
pub(crate) fn fail_at(path: &Path) {
    INJECTED.lock().unwrap().push(path.to_owned());
}

#[cfg(test)]
pub(super) fn fail_if_injected(path: &Path) -> std::io::Result<()> {
    let mut injected = INJECTED.lock().unwrap();
    match injected.iter().position(|p| p == path) {
        Some(at) => {
            injected.remove(at);
            Err(std::io::Error::other("injected failure"))
        }
        None => Ok(()),
    }
}
