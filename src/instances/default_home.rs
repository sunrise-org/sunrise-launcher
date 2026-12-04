//! Where the default profile, "Sunrise", lives: `instances/sunrise` in the game folder, like
//! every profile the player makes. Earlier launchers played it in the game folder itself, so its
//! worlds and options sat beside `instances/`, the sign-in sessions and the registry packs. Those
//! files move once, at startup, by renames inside the game folder.
//!
//! The game folder says which layout it has, so every launcher process agrees without a setting:
//! [`MOVED`] is there once the profile lives in `instances/sunrise`, and a game folder without
//! it that still holds profile files is one whose move hasn't happened (the game was running, or
//! a file was in the way). Until it has, the default profile stays the game folder itself.
use super::*;

/// In the game folder once the default profile lives in `instances/sunrise`. What a game started
/// outside the launcher writes into the game folder afterwards is not taken for a profile to move.
const MOVED: &str = ".default-profile-moved";
/// In the game folder while the profile's files are on their way: written before the first
/// rename and removed after the last, so an interrupted move is continued, not taken for a
/// conflict.
const MOVING: &str = ".default-profile-moving";
const BROWSER: &str = "mod-browser";
/// The signed registry's cache (`browser::sunrise::v2`) inside [`BROWSER`]: one for every profile.
const REGISTRY_CACHE: &str = "registry-v2";

/// What stays in the game folder: the other profiles and packs, what every profile shares, and
/// the launcher's own bookkeeping. Everything else there is the default profile's.
const SHARED: &[&str] = &[
    OWN,
    STAGING,
    "ports",
    "sunrise-packs",
    "sessions",
    "bug-reports",
    GATES,
    RETIRED,
    MOVED,
    MOVING,
    // The game folder's own gates as a profile: held while its files move, so they can't.
    ".install-txn.lock",
    ".mod-browser.lock",
];

/// The default profile's game folder, by the default game home.
pub fn default_home() -> PathBuf {
    default_home_in(&backend::game_home())
}

/// The default profile's game folder in `game_home`: `instances/sunrise`, or `game_home` itself
/// while an earlier launcher's files are still waiting there to move.
pub fn default_home_in(game_home: &Path) -> PathBuf {
    let there = |name: &str| fs::symlink_metadata(game_home.join(name)).is_ok();
    let waiting =
        || there(MOVING) || profile_entries(game_home, &[]).is_ok_and(|found| !found.is_empty());
    if there(MOVED) || !waiting() {
        game_home.join(OWN).join(DEFAULT)
    } else {
        game_home.to_owned()
    }
}

/// Whether nothing has used `game_home` yet: it is missing, or holds only [`MOVED`].
pub(super) fn untouched(game_home: &Path) -> bool {
    match fs::read_dir(game_home) {
        Ok(entries) => entries
            .map(|entry| entry.map(|entry| entry.file_name()))
            .all(|name| name.is_ok_and(|name| name == MOVED)),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// The default profile's entries in a game folder of the old layout, as paths inside it.
/// [`BROWSER`] is listed child by child, because the registry's cache in it stays. `kept` are
/// folders that must not move even if someone put them here (the launcher's own data).
fn profile_entries(game: &Path, kept: &[PathBuf]) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let entries = match fs::read_dir(game) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let name = PathBuf::from(entry?.file_name());
        let path = game.join(&name);
        if SHARED.iter().any(|shared| name.as_os_str() == *shared)
            || kept.iter().any(|kept| kept.starts_with(&path))
        {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        if name.as_os_str() == BROWSER && meta.is_dir() && !crate::native_cache::linked(&meta) {
            for child in fs::read_dir(&path)? {
                let child = child?.file_name();
                if child != REGISTRY_CACHE {
                    found.push(name.join(child));
                }
            }
        } else {
            found.push(name);
        }
    }
    found.sort();
    Ok(found)
}

/// Why the default profile's files did not move.
#[derive(Debug)]
pub enum MoveRefused {
    /// The game folder was not admitted as a profile, in admission's own words: a game plays in
    /// it, or a change to its mods could not be settled.
    Profile(String),
    /// Its first game is still being prepared, and that record names the folder it is in.
    Preparing,
    /// Something is already where the profile, or one of its entries, would go.
    Occupied(PathBuf),
    /// A link where a real folder is needed, or one whose target is written relative to where
    /// it sits now and would point elsewhere once moved.
    Linked(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for MoveRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::{tr, trf};
        let shown = |path: &Path| path.display().to_string();
        match self {
            Self::Profile(refusal) => f.write_str(refusal),
            Self::Preparing => f.write_str(tr(
                "The Sunrise profile is still preparing its first game. Its files move to their own folder once that has finished.",
            )),
            Self::Occupied(path) => f.write_str(&trf(
                "{path} already exists, so the Sunrise profile's files were not moved into it. Move one of the two away and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Linked(path) => f.write_str(&trf(
                "{path} is a link, so the Sunrise profile's files were not moved. Replace the link with the folder it points to and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

/// Why this process's startup left the default profile in the game folder, for the window to say.
static REFUSED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Moves the default profile's files from the game folder into `instances/sunrise`, if an
/// earlier launcher left them there. Run at startup, before anything reads the profile. A
/// refusal is logged, and kept for [`default_home_refusal`].
pub fn migrate_default_home() {
    let (data, build) = (backend::data_dir(), backend::build_dir());
    let refusal = migrate_default_home_in(&backend::game_home(), &data, &[&data, &build])
        .err()
        .map(|refused| {
            crate::i18n::trf(
                "The Sunrise profile's files are still in the game folder: {error}",
                &[("error", &refused.to_string())],
            )
        });
    if let Some(refusal) = &refusal {
        crate::elog!("{refusal}");
    }
    *REFUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = refusal;
}

/// What [`migrate_default_home`] refused with when this process started, if it did.
pub fn default_home_refusal() -> Option<String> {
    REFUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// [`migrate_default_home`] for one game folder: the entries that moved. It may run again at any
/// point: a finished move does nothing, and an interrupted one continues. Nothing moves while
/// the game plays in the folder or a mod change is unfinished there, and an entry already at its
/// destination is never replaced: the move is refused before it starts, and the profile stays
/// where it was.
pub(crate) fn migrate_default_home_in(
    game_home: &Path,
    data: &Path,
    kept: &[&Path],
) -> Result<Vec<PathBuf>, MoveRefused> {
    let at = |path: &Path| {
        let path = path.to_owned();
        move |e| MoveRefused::Io(path, e)
    };
    if fs::symlink_metadata(game_home.join(MOVED)).is_ok() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(game_home).map_err(at(game_home))?;
    let root = game_home.canonicalize().map_err(at(game_home))?;
    let kept: Vec<PathBuf> = kept.iter().filter_map(|p| p.canonicalize().ok()).collect();
    // A game folder that is also the launcher's own (both overrides naming one folder) holds
    // both sides' files with nothing to tell them apart: the profile stays the folder itself.
    if kept.contains(&root) {
        return Ok(Vec::new());
    }
    let home = root.join(OWN).join(DEFAULT);
    if profile_entries(&root, &kept).map_err(at(&root))?.is_empty() {
        // A move that stopped after its last rename still owes the launcher's saved paths.
        if fs::symlink_metadata(root.join(MOVING)).is_ok() {
            follow_saved_paths(data, game_home, &home)?;
        }
        finish(&root).map_err(at(&root))?;
        return Ok(Vec::new());
    }
    // The game folder is still a profile here: its own gate proves no game plays in it, and
    // admission settles a mod change a crash left half done, whose journal names this folder.
    let profile = ManagedProfile::open_at(&root, data, &root).map_err(MoveRefused::Profile)?;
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
    let entries = profile_entries(&root, &kept).map_err(at(&root))?;
    let resuming = fs::symlink_metadata(root.join(MOVING)).is_ok();
    check_destination(&root, &entries, resuming)?;
    durable::replace(&root, &root.join(MOVING), b"").map_err(at(&root))?;
    let mut moved = Vec::new();
    if let Err(error) = move_entries(&root, &entries, &mut moved) {
        let restored = moved
            .iter()
            .rev()
            .all(|entry| durable::move_new_entry(&home.join(entry), &root.join(entry)).is_ok());
        if restored && !resuming {
            let _ = fs::remove_dir(home.join(BROWSER));
            let _ = fs::remove_dir(&home);
            let _ = fs::remove_file(root.join(MOVING));
        }
        return Err(MoveRefused::Io(root, error));
    }
    let _ = fs::remove_dir(root.join(BROWSER));
    follow_saved_paths(data, game_home, &home)?;
    finish(&root).map_err(at(&root))?;
    for entry in &moved {
        crate::launcher_log::line(format!(
            "Sunrise: moved {} into the Sunrise profile's folder",
            entry.display()
        ));
    }
    Ok(moved)
}

/// Puts a private copy of a game folder in the old layout (one being imported) into the new one,
/// so merging it into a game folder adds to the default profile there. The copy of the launcher's
/// files in `launcher` already names its paths in `joined`, the game folder the copy will join.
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
    move_entries(&root, &entries, &mut Vec::new()).map_err(at)?;
    let _ = fs::remove_dir(root.join(BROWSER));
    follow_saved_paths(launcher, joined, &root.join(OWN).join(DEFAULT))
}

/// Points the paths the launcher saved (a background picture among the screenshots, a server's
/// folder) at where the default profile's entries are now: `home` holds them, and the saved
/// paths name them in `game_home`. A file that is missing or not what the launcher writes holds
/// no path to follow.
fn follow_saved_paths(data: &Path, game_home: &Path, home: &Path) -> Result<(), MoveRefused> {
    use serde_json::Value;
    let follow = |value: &mut Value| {
        let Some(saved) = value.as_str().map(PathBuf::from) else {
            return false;
        };
        #[cfg(windows)]
        let inside = Path::new(&saved.to_string_lossy().to_lowercase())
            .starts_with(game_home.to_string_lossy().to_lowercase());
        #[cfg(not(windows))]
        let inside = saved.starts_with(game_home);
        let rest: PathBuf = saved
            .components()
            .skip(game_home.components().count())
            .collect();
        let entry = rest.components().next().map(|first| first.as_os_str());
        let moved = entry.is_some_and(|entry| {
            !SHARED.iter().any(|shared| entry == *shared)
                && fs::symlink_metadata(home.join(entry)).is_ok()
        });
        if inside && moved {
            let now = game_home.join(OWN).join(DEFAULT).join(rest);
            *value = Value::String(now.to_string_lossy().into_owned());
        }
        inside && moved
    };
    for name in [crate::paths::SETTINGS, "servers.json"] {
        let path = data.join(name);
        let Some(mut saved) = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            continue;
        };
        let mut changed = false;
        if let Some(servers) = saved.as_array_mut() {
            for dir in servers
                .iter_mut()
                .filter_map(|server| server.get_mut("dir"))
            {
                changed |= follow(dir);
            }
        } else {
            for key in ["minecraft_dir", "server_dir", "background"] {
                changed |= saved.get_mut(key).is_some_and(follow);
            }
        }
        if changed {
            let bytes = serde_json::to_vec_pretty(&saved).expect("a JSON value serializes");
            durable::replace(data, &path, &bytes).map_err(|e| MoveRefused::Io(path, e))?;
        }
    }
    Ok(())
}

/// Refuses the move before anything changes when it could lose or break something: a file
/// already where an entry would go, a profile folder that someone else filled, or a link whose
/// target is written relative to where it sits now.
fn check_destination(root: &Path, entries: &[PathBuf], resuming: bool) -> Result<(), MoveRefused> {
    let unreadable = |path: &Path, e| MoveRefused::Io(path.to_owned(), e);
    let home = root.join(OWN).join(DEFAULT);
    // A real folder, or nothing there yet.
    let folder = |path: &Path| match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !crate::native_cache::linked(&meta) => Ok(true),
        Ok(_) => Err(MoveRefused::Linked(path.to_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(unreadable(path, e)),
    };
    folder(&root.join(OWN))?;
    if folder(&home)? && !resuming {
        let mut inside = fs::read_dir(&home).map_err(|e| unreadable(&home, e))?;
        if inside.next().is_some() {
            return Err(MoveRefused::Occupied(home));
        }
    }
    for entry in entries {
        let from = root.join(entry);
        let meta = fs::symlink_metadata(&from).map_err(|e| unreadable(&from, e))?;
        if crate::native_cache::linked(&meta)
            && !fs::read_link(&from).is_ok_and(|target| target.is_absolute())
        {
            return Err(MoveRefused::Linked(from));
        }
        let to = home.join(entry);
        if entry.parent().is_some_and(|p| p == Path::new(BROWSER)) {
            folder(&home.join(BROWSER))?;
        }
        match fs::symlink_metadata(&to) {
            Ok(_) => return Err(MoveRefused::Occupied(to)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(unreadable(&to, e)),
        }
    }
    Ok(())
}

/// Renames each entry into the default profile's folder, remembering in `moved` what got there.
fn move_entries(root: &Path, entries: &[PathBuf], moved: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let own = creation_parent(root, OWN)?;
    let home = creation_parent(&own, DEFAULT)?;
    for entry in entries {
        if entry.parent().is_some_and(|p| p == Path::new(BROWSER)) {
            creation_parent(&home, BROWSER)?;
        }
        durable::move_new_entry(&root.join(entry), &home.join(entry))?;
        moved.push(entry.clone());
    }
    durable::sync_dir(&home)?;
    durable::sync_dir(root)
}

/// Records that the game folder has the new layout: [`MOVED`] first, so a crash between the two
/// leaves a folder that is already read as moved.
fn finish(root: &Path) -> std::io::Result<()> {
    durable::replace(root, &root.join(MOVED), b"")?;
    match fs::remove_file(root.join(MOVING)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => durable::sync_dir(root),
    }
}
