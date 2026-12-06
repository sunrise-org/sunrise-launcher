//! The Create a server dialog's state: which of its screens shows (the three ways to start, then
//! the screen of the one chosen), the new world's rules, the world picked or the file chosen,
//! and the EULA question before the server is made. Its view is in `hosting/create.rs`.
use super::hosting::pick_world::PickWorld;
use super::*;

/// The Create dialog's answers.
pub(crate) struct Create {
    pub(super) step: Step,
    /// `survival`, `creative` or `hardcore`: Hardcore is survival on Hard that ends with a death.
    pub(super) mode: &'static str,
    pub(super) difficulty: &'static str,
    /// One of my worlds: the profiles, their worlds and the one picked.
    pub(super) pick: PickWorld,
    /// A world file: the file or folder chosen and what was found in it.
    pub(super) file: Option<Chosen>,
    /// The Minecraft EULA was accepted.
    pub(super) eula: bool,
    /// Create was pressed before the EULA was accepted: the EULA question shows.
    pub(super) eula_missing: bool,
}

/// The screen of the Create dialog.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Step {
    /// Where the world comes from: the three cards.
    Start,
    New,
    Mine,
    File,
}

/// The world file or folder chosen.
pub(super) struct Chosen {
    pub(super) path: PathBuf,
    /// What is in it; None while it is still being looked through.
    pub(super) found: Option<Found>,
}

/// What a chosen file or folder holds.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found {
    /// A .zip, its size: a world is looked for in it as the server is made.
    Zip { size: u64 },
    /// A world folder.
    World {
        size: u64,
        name: String,
        mode: &'static str,
        version: Option<String>,
        /// The mods it was played with that a new server lacks.
        mods: Vec<String>,
    },
    /// A server's folder: it is added as it is.
    Server {
        size: u64,
        world: String,
        players: usize,
        operators: usize,
        port: Option<u16>,
    },
    /// Neither a world nor a server.
    Nothing,
}

impl Found {
    /// What `path` holds: a server's folder (its server.toml, or a vanilla server's
    /// server.properties), a world folder (a readable level.dat), a .zip, or nothing to use. Reads
    /// the whole folder for its size, so it runs off the window's thread.
    pub(super) fn of(path: &Path) -> Found {
        let size = size_of(path);
        if path.is_file() {
            let zip = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
            return if zip {
                Found::Zip { size }
            } else {
                Found::Nothing
            };
        }
        if path.join("server.toml").is_file() || path.join("server.properties").is_file() {
            let (world, port) = server_world_and_port(path);
            return Found::Server {
                size,
                world,
                players: servers::names(path, "whitelist.json").len(),
                operators: servers::names(path, "ops.json").len(),
                port,
            };
        }
        match sunrise_launcher::worlds::world_at(path) {
            Some(world) => Found::World {
                size,
                mods: super::hosting::pick_world::world_mods(&world),
                name: world.name,
                mode: world.mode,
                version: world.version,
            },
            None => Found::Nothing,
        }
    }

    /// The name a server made from it starts with, if what was found names one.
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Found::World { name, .. } => Some(name),
            _ => None,
        }
    }
}

/// The last part of `path`, as the name of what it holds.
pub(super) fn folder_name(path: &Path) -> String {
    path.file_stem().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Bytes on disk of a file, or of every file in a folder (links are not followed).
fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size_of(&e.path()))
        .sum()
}

/// A server folder's world folder and port: from server.toml (`[world] name`, `[server] port`),
/// else from a vanilla server's server.properties (`level-name`, `server-port`).
fn server_world_and_port(dir: &Path) -> (String, Option<u16>) {
    if dir.join("server.toml").is_file() {
        let port = std::fs::read_to_string(dir.join("server.toml"))
            .ok()
            .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
            .and_then(|c| c.get("server")?.get("port")?.as_integer())
            .and_then(|p| u16::try_from(p).ok());
        return (servers::world::world_folder(dir), port);
    }
    let text = std::fs::read_to_string(dir.join("server.properties")).unwrap_or_default();
    let value = |key: &str| {
        text.lines()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim().to_string())
    };
    let world = value("level-name")
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| "world".to_string());
    (world, value("server-port").and_then(|p| p.parse().ok()))
}

/// A player name Minecraft accepts: 3 to 16 letters, digits or underscores.
pub(super) fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests;
