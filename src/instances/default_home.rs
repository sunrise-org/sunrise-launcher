//! The default profile's folder, `instances/sunrise`, and the move of old-layout files into it.
//! [`MOVED`] marks a finished move; [`MOVING`] an unfinished one, which blocks profile writes.
use super::*;

mod pinned;
mod preflight;
mod saved_paths;
mod transaction;

pub(crate) use saved_paths::keep_followed_paths;
pub(crate) use transaction::arrange_default_home;
#[cfg(test)]
pub(crate) use transaction::fail_at;
pub(crate) use transaction::migrate_default_home_in;

/// In the game folder once the default profile lives in `instances/sunrise`.
const MOVED: &str = ".default-profile-moved";
/// In the game folder while the move is unfinished: its inventory and destination.
const MOVING: &str = ".default-profile-moving";
const BROWSER: &str = "mod-browser";
/// The signed registry's cache (`browser::sunrise::v2`) inside [`BROWSER`]: one for every profile.
const REGISTRY_CACHE: &str = "registry-v2";
/// The game folder's own gate: held by the move, and by the game while it plays there.
const GATE: &str = ".install-txn.lock";

/// What stays in the game folder; everything else there is the default profile's.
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
    GATE,
    ".mod-browser.lock",
];

/// `name` as Windows and macOS compare names, so `Sessions` is `sessions` there.
fn folded(name: &std::ffi::OsStr) -> Option<String> {
    name.to_str().map(|name| name.to_uppercase().to_lowercase())
}

/// Whether `name` is the entry `ours`: in any case where the file system ignores case, so
/// `Sessions` beside `sessions` on Linux is a folder of the profile's like any other.
fn same_name(name: &std::ffi::OsStr, ours: &str) -> bool {
    match cfg!(any(windows, target_os = "macos")) {
        true => folded(name).is_some_and(|name| name == ours),
        false => name == ours,
    }
}

fn shared(name: &std::ffi::OsStr) -> bool {
    SHARED.iter().any(|ours| same_name(name, ours))
}

/// Whether `name` in `instances/` is the default profile's folder, in any spelling.
pub(super) fn is_default_name(name: &std::ffi::OsStr) -> bool {
    same_name(name, DEFAULT)
}

/// The default profile's game folder, by the default game home.
pub fn default_home() -> PathBuf {
    default_home_in(&backend::game_home())
}

/// `instances/sunrise` in `game_home`, or `game_home` while old-layout files are still there.
pub fn default_home_in(game_home: &Path) -> PathBuf {
    let there = |name: &str| fs::symlink_metadata(game_home.join(name)).is_ok();
    let waiting = || profile_entries(game_home, &[]).is_ok_and(|found| !found.is_empty());
    if there(MOVING) || !there(MOVED) && waiting() {
        game_home.to_owned()
    } else {
        game_home.join(OWN).join(DEFAULT)
    }
}

/// [`default_homes_in`] by the default game home.
pub fn default_homes() -> Vec<PathBuf> {
    default_homes_in(&backend::game_home())
}

/// The folders the default profile's files are in: two while a move is unfinished.
pub fn default_homes_in(game_home: &Path) -> Vec<PathBuf> {
    let mut homes = vec![default_home_in(game_home)];
    if moving(game_home) {
        homes.push(game_home.join(OWN).join(DEFAULT));
    }
    homes
}

fn moving(game_home: &Path) -> bool {
    fs::symlink_metadata(game_home.join(MOVING)).is_ok()
}

/// [`default_home_in`] for a change: refused mid-move or when its folders are not real folders.
pub fn writable_default_home_in(game_home: &Path) -> Result<PathBuf, MoveRefused> {
    if moving(game_home) {
        return Err(MoveRefused::Unfinished);
    }
    let home = default_home_in(game_home);
    if home != game_home {
        preflight::check_layout(game_home)?;
    }
    Ok(home)
}

/// The default profile's folder held for a write outside a profile's admission (a setting, a
/// report): while it is still the game folder, no move starts until this is dropped. Any number
/// of writers hold it together.
pub struct DefaultHome {
    pub path: PathBuf,
    _gate: Option<NameGate>,
}

impl std::ops::Deref for DefaultHome {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

/// [`claim_default_home_in`] by the default game home.
pub fn claim_default_home() -> Result<DefaultHome, MoveRefused> {
    claim_default_home_in(&backend::game_home())
}

/// [`writable_default_home_in`], held. The move takes the profile folder's gate alone before it
/// lists what moves and keeps it until the move is recorded; writers share it. A write into the
/// game folder under it is either moved with the rest or made after the move, never left behind.
pub(crate) fn claim_default_home_in(game_home: &Path) -> Result<DefaultHome, MoveRefused> {
    let path = writable_default_home_in(game_home)?;
    if path != game_home {
        return Ok(DefaultHome { path, _gate: None });
    }
    let gate = lifecycle::gate_path(game_home, OWN, DEFAULT.as_ref())
        .and_then(|gate| NameGate::try_open(&gate, true))
        .map_err(MoveRefused::Profile)?
        .ok_or(MoveRefused::Unfinished)?;
    Ok(DefaultHome {
        path: writable_default_home_in(game_home)?,
        _gate: Some(gate),
    })
}

/// The default profile's folder, made if it is missing, for the player to open.
pub fn default_folder_to_open() -> Result<PathBuf, MoveRefused> {
    default_folder_to_open_in(&backend::game_home())
}

pub(super) fn default_folder_to_open_in(game_home: &Path) -> Result<PathBuf, MoveRefused> {
    let home = writable_default_home_in(game_home)?;
    fs::create_dir_all(&home).map_err(|e| MoveRefused::Io(home.clone(), e))?;
    Ok(home)
}

/// With the gate held: refuses the default profile mid-move, or the game folder after the move.
pub(crate) fn admits(game: &Path, home: &Path) -> Result<(), MoveRefused> {
    let (Ok(root), Ok(home)) = (game.canonicalize(), home.canonicalize()) else {
        return Ok(());
    };
    let in_instances = home.parent() == Some(&root.join(OWN));
    let default = home == root || in_instances && home.file_name().is_some_and(is_default_name);
    if !default {
        return Ok(());
    }
    if moving(&root) {
        return Err(MoveRefused::Unfinished);
    }
    if home == root && fs::symlink_metadata(root.join(MOVED)).is_ok() {
        return Err(MoveRefused::Profile(lifecycle::changed()));
    }
    Ok(())
}

/// Whether nothing has used `game_home` yet: it is missing, or holds only the move's marks and gates.
pub(super) fn untouched(game_home: &Path) -> bool {
    match fs::read_dir(game_home) {
        Ok(entries) => entries
            .map(|entry| entry.map(|entry| entry.file_name()))
            .all(|name| {
                name.is_ok_and(|name| [MOVED, GATE, GATES].iter().any(|ours| name == *ours))
            }),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// The old layout's profile entries in `game`, `mod-browser` child by child, never under `kept`.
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
        if shared(name.as_os_str()) || kept.iter().any(|kept| kept.starts_with(&path)) {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        if same_name(name.as_os_str(), BROWSER)
            && meta.is_dir()
            && !crate::native_cache::linked(&meta)
        {
            for child in fs::read_dir(&path)? {
                let child = child?.file_name();
                if !same_name(&child, REGISTRY_CACHE) {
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
    /// Admission refused the game folder: a game plays in it, or a mod change is unsettled.
    Profile(String),
    /// The move is unfinished: until it finishes, nothing writes to the profile.
    Unfinished,
    /// Its first game is still being prepared, and that record names the folder it is in.
    Preparing,
    /// A game started outside the launcher has this world open.
    Playing(PathBuf),
    /// Something is already where the profile, or one of its entries, would go.
    Occupied(PathBuf),
    /// A file where a folder is needed.
    NotFolder(PathBuf),
    /// A link where a real folder is needed, or one that would point elsewhere once moved.
    Linked(PathBuf),
    /// A folder the unfinished move recorded was replaced since.
    Changed(PathBuf),
    /// An entry the unfinished move recorded is in neither folder now.
    Lost(PathBuf),
    /// The move failed, and these entries could not be put back where they were.
    Stranded(Box<MoveRefused>, Vec<PathBuf>),
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for MoveRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::{tr, trf};
        let shown = |path: &Path| path.display().to_string();
        match self {
            Self::Profile(refusal) => f.write_str(refusal),
            Self::Unfinished => f.write_str(tr(
                "The Sunrise profile's files are still moving to their own folder, so nothing in it can change yet. Start the launcher again to finish the move.",
            )),
            Self::Preparing => f.write_str(tr(
                "The Sunrise profile is still preparing its first game. Its files move to their own folder once that has finished.",
            )),
            Self::Playing(world) => f.write_str(&trf(
                "The world {path} is open in a game. Close the game and start the launcher again.",
                &[("path", &shown(world))],
            )),
            Self::Occupied(path) => f.write_str(&trf(
                "{path} already exists, so the Sunrise profile's files were not moved into it. Move one of the two away and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::NotFolder(path) => f.write_str(&trf(
                "{path} is a file where the Sunrise profile needs a folder. Move it away and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Linked(path) => f.write_str(&trf(
                "{path} is a link, so the Sunrise profile's files were not moved. Replace the link with the folder it points to and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Changed(path) => f.write_str(&trf(
                "{path} was replaced while the Sunrise profile's files were moving into it. Put the folder back and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Lost(path) => f.write_str(&trf(
                "{path} was among the Sunrise profile's files to move and is now in neither folder. Put it back and start the launcher again.",
                &[("path", &shown(path))],
            )),
            Self::Stranded(cause, entries) => {
                let entries: Vec<String> = entries.iter().map(|e| shown(e)).collect();
                f.write_str(&trf(
                    "{error}. These could not be moved back and stay in the Sunrise profile's folder: {entries}. Start the launcher again to finish the move.",
                    &[("error", &cause.to_string()), ("entries", &entries.join(", "))],
                ))
            }
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl From<MoveRefused> for String {
    fn from(refused: MoveRefused) -> Self {
        refused.to_string()
    }
}

/// Why this process's startup left the default profile in the game folder, for the window to say.
static REFUSED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Moves an earlier launcher's files into `instances/sunrise` at startup; logs and keeps a refusal.
pub fn migrate_default_home() {
    let (game, data, build) = (
        backend::game_home(),
        backend::data_dir(),
        backend::build_dir(),
    );
    let refusal = migrate_default_home_in(&game, &data, &[&data, &build])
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
    // The mod tools ask admission once they hold a folder: another process may move it meanwhile.
    for home in [game.clone(), game.join(OWN).join(DEFAULT)] {
        if !home.is_dir() {
            continue;
        }
        let (game, at) = (game.clone(), home.clone());
        let refusal = move || admits(&game, &at).err().map(|refused| refused.to_string());
        if let Err(error) = sunrise_launcher_smod::install_lock::refuse_home(&home, refusal) {
            crate::elog!("{}: {error}", home.display());
        }
    }
    *REFUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = refusal;
}

/// What [`migrate_default_home`] refused with when this process started, unless another process
/// has finished the move since.
pub fn default_home_refusal() -> Option<String> {
    let mut refused = REFUSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if refused.is_some() && finished(&backend::game_home()) {
        *refused = None;
    }
    refused.clone()
}

/// Whether the move into `instances/sunrise` is recorded as done.
pub(super) fn finished(game_home: &Path) -> bool {
    fs::symlink_metadata(game_home.join(MOVED)).is_ok() && !moving(game_home)
}
