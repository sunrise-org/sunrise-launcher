//! A hosted server's world: what it is, and copying it to a profile, saving it as a zip, making it
//! again or putting another in its place. The world is the folder `server.toml` names (`[world] name`), inside the
//! server's. Before a world is thrown away `sunrise-server backup` keeps a copy, so a reset or a
//! replace can be undone from the Backups list.

use super::*;
use std::time::SystemTime;

/// The world's folder when `server.toml` names none.
const DEFAULT_FOLDER: &str = "world";
/// Where a replacing world is extracted, beside the world it replaces.
const STAGED: &str = ".world-import";
/// Where the old world waits while the new one moves in.
const SET_ASIDE: &str = ".world-old";
/// The lock a running game holds on its world: never part of a copy.
const LOCK: &str = "session.lock";

/// What the server's world is, read from its files.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldFacts {
    /// `LevelName`, else the folder's name.
    pub name: String,
    /// Its folder in the server's.
    pub folder: String,
    pub seed: Option<String>,
    /// Bytes on disk, every file in its folder.
    pub size_bytes: u64,
    /// When its folder was made, where the system knows.
    pub created: Option<SystemTime>,
}

/// The seed a reset world is made with.
#[derive(Clone, Debug, PartialEq)]
pub enum Seed {
    /// The one the world has now, so the same landscape comes back.
    Same,
    /// Another one, or a random one when `None` (or blank).
    New(Option<String>),
}

/// The world's folder name, as `server.toml` names it (read from the file, like [`game_mode`]).
pub fn world_folder(dir: &Path) -> String {
    fs::read_to_string(dir.join("server.toml"))
        .ok()
        .and_then(|text| toml::from_str::<toml::Value>(&text).ok())
        .and_then(|config| Some(config.get("world")?.get("name")?.as_str()?.to_string()))
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FOLDER.to_string())
}

/// The world's facts, read from its folder and its level.dat.
pub fn facts(dir: &Path) -> WorldFacts {
    let folder = world_folder(dir);
    let path = dir.join(&folder);
    let name = worlds::level_dat(&path.join("level.dat"))
        .and_then(|root| match root.get("Data")?.get("LevelName")? {
            sunrise_launcher_nbt::Tag::String(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| folder.clone());
    WorldFacts {
        name,
        seed: world_seed(dir, &path).map(|seed| seed.to_string()),
        size_bytes: size(&path),
        created: fs::metadata(&path).and_then(|m| m.created()).ok(),
        folder,
    }
}

/// Copies the world into `profile`'s saves, as Add a world does, and returns where it went. A
/// running server writes everything to disk first and holds further saves until the copy is made.
pub fn download(
    dir: &Path,
    profile: &crate::instances::Instance,
    log: &dyn Fn(String),
) -> Result<PathBuf, Problem> {
    let world = world_path(dir)?;
    let api = Api::open(dir).filter(|api| api.status().is_some_and(|s| s.running()));
    with_saves_held(api.as_ref(), log, || {
        log(tr("Copying the world to your profile").into());
        worlds::import(profile, &world)
            .map(|world| world.path)
            .map_err(|e| Problem::plain(String::from(e)))
    })
}

/// Saves the world, every file of it but its lock, as a zip at `to`, its files in a folder named
/// after the world's folder (as Add a world and Replace world read it). A running server writes
/// everything to disk first and holds further saves until the zip is written. The zip is written
/// beside `to` and moved there only once whole, so a failed export leaves nothing half made.
pub fn export(dir: &Path, to: &Path, log: &dyn Fn(String)) -> Result<PathBuf, Problem> {
    let world = world_path(dir)?;
    if !world.join("level.dat").is_file() {
        return Err(Problem::plain(tr(
            "The server has no world yet: start it once first.",
        )));
    }
    let api = Api::open(dir).filter(|api| api.status().is_some_and(|s| s.running()));
    with_saves_held(api.as_ref(), log, || {
        log(tr("Packing the world").into());
        let part = to.with_extension("zip.part");
        let written = zip_world(&world, &part, log).and_then(|()| fs::rename(&part, to));
        written.map(|()| to.to_path_buf()).map_err(|e| {
            let _ = fs::remove_file(&part);
            Problem::plain(trf(
                "Couldn't export the world: {error}",
                &[("error", &e.to_string())],
            ))
        })
    })
}

/// Writes every file under `world` but its lock to a zip at `to`, under the world's folder name,
/// saying how far it is at every tenth of the files.
pub(super) fn zip_world(world: &Path, to: &Path, log: &dyn Fn(String)) -> std::io::Result<()> {
    let top = world.file_name().map_or_else(
        || DEFAULT_FOLDER.into(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut files = Vec::new();
    world_files(world, "", &mut files)?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(fs::File::create(to)?));
    let options = zip::write::SimpleFileOptions::default().large_file(true);
    let total = files.len();
    let mut told = 0;
    for (n, (rel, path)) in files.iter().enumerate() {
        zip.start_file(format!("{top}/{rel}"), options)
            .map_err(std::io::Error::other)?;
        std::io::copy(&mut fs::File::open(path)?, &mut zip)?;
        let tenth = (n + 1) * 10 / total;
        if tenth > told {
            told = tenth;
            log(trf(
                "Packed {done} of {total} files",
                &[
                    ("done", &(n + 1).to_string()),
                    ("total", &total.to_string()),
                ],
            ));
        }
    }
    zip.finish().map_err(std::io::Error::other)?.flush()
}

/// Every file under `dir`, by its path from the world's folder with `/`, in name order, the
/// world's lock left out and links not followed.
fn world_files(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}{name}");
        match entry.file_type()? {
            kind if kind.is_dir() => world_files(&entry.path(), &format!("{path}/"), out)?,
            kind if kind.is_file() && !(rel.is_empty() && name == LOCK) => {
                out.push((path, entry.path()))
            }
            _ => {}
        }
    }
    Ok(())
}

/// Runs `copy` while a running server (`api`) holds its saves: `save-off` and `save-all flush`
/// first, and `save-on` after, whatever became of the flush or the copy, once `save-off` worked.
/// The copy is skipped when the flush fails, since the files on disk may be half written.
pub(super) fn with_saves_held<T>(
    api: Option<&Api>,
    log: &dyn Fn(String),
    copy: impl FnOnce() -> Result<T, Problem>,
) -> Result<T, Problem> {
    let Some(api) = api else {
        return copy();
    };
    log(tr("Saving the world").into());
    api.command("save-off").map_err(Problem::plain)?;
    let copied = api
        .command("save-all flush")
        .map_err(Problem::plain)
        .and_then(|_| copy());
    let resumed = api.command("save-on").map_err(Problem::plain);
    // The flush's or the copy's problem comes first; saving that didn't resume is the next.
    let copied = copied?;
    resumed.map(|_| copied)
}

/// Makes the world again: a backup is made, then the world is removed and the server's seed set,
/// so the next start makes a new one. The server must be stopped first.
pub fn reset(dir: &Path, seed: Seed, log: &dyn Fn(String)) -> Result<(), Problem> {
    stopped(dir)?;
    let world = world_path(dir)?;
    // The seed is read before the world goes: "the same" is the one it was made with.
    let old = world_seed(dir, &world);
    log(tr("Backing up the world").into());
    run_streamed(dir, &backup_args("before-reset"), log)?;
    let seed = seed_setting(&seed, old);
    let set: Vec<&str> = seed.iter().map(String::as_str).collect();
    run(dir, &set)?;
    log(tr("Removing the world").into());
    remove_world(dir, &world)
}

/// Puts the world at `source` (a world folder, or a zip of one) in place of the server's. A backup
/// is made first, and the old world stays in place when anything fails. The server must be stopped.
pub fn replace(dir: &Path, source: &Path, log: &dyn Fn(String)) -> Result<(), Problem> {
    stopped(dir)?;
    let world = world_path(dir)?;
    log(tr("Backing up the world").into());
    run_streamed(dir, &backup_args("before-replace"), log)?;
    log(trf(
        "Importing the world {folder}",
        &[("folder", &source.display().to_string())],
    ));
    let staged = dir.join(STAGED);
    let _ = fs::remove_dir_all(&staged);
    if let Err(e) = worlds::extract_world(source, &staged) {
        let _ = fs::remove_dir_all(&staged);
        return Err(Problem::plain(String::from(e)));
    }
    swap_in(dir, &staged, &world).map_err(|e| {
        let _ = fs::remove_dir_all(&staged);
        Problem::plain(trf(
            "Couldn't put the new world in place: {error}",
            &[("error", &e.to_string())],
        ))
    })
}

/// The seed of the world in `world`, as its files keep it ([`worlds::seed`]), else the one
/// `server.toml` asks for (made into a number as the game makes it).
pub(super) fn world_seed(dir: &Path, world: &Path) -> Option<i64> {
    worlds::seed(world).or_else(|| configured_seed(dir))
}

/// `[world] seed` in `server.toml`, as the game reads it: a number as it is, other words by their
/// Java hash, blank as none.
fn configured_seed(dir: &Path) -> Option<i64> {
    let text = fs::read_to_string(dir.join("server.toml")).ok()?;
    let config = toml::from_str::<toml::Value>(&text).ok()?;
    let seed = match config.get("world")?.get("seed")? {
        toml::Value::Integer(n) => return Some(*n),
        toml::Value::String(s) => s.trim().to_string(),
        _ => return None,
    };
    if seed.is_empty() {
        return None;
    }
    Some(seed.parse().unwrap_or_else(|_| java_hash(&seed)))
}

/// Java's `String.hashCode`, which the game makes a seed of words with.
pub(super) fn java_hash(text: &str) -> i64 {
    let hash = (text.encode_utf16()).fold(0i32, |h, unit| {
        h.wrapping_mul(31).wrapping_add(i32::from(unit))
    });
    i64::from(hash)
}

/// The `sunrise-server backup` arguments for a backup named after why it was made.
pub(super) fn backup_args(reason: &str) -> [&str; 2] {
    ["backup", reason]
}

/// The `config set` that makes the next world with `seed`: for [`Seed::Same`], the old world's
/// seed pinned (blank, so random, when it had none to read).
pub(super) fn seed_setting(seed: &Seed, old: Option<i64>) -> Vec<String> {
    let value = match seed {
        Seed::Same => old.map(|s| s.to_string()).unwrap_or_default(),
        Seed::New(seed) => seed.as_deref().map(str::trim).unwrap_or("").to_string(),
    };
    vec!["config".into(), "set".into(), format!("world.seed={value}")]
}

/// The world's folder, refused when `server.toml` names one outside the server's folder.
pub(super) fn world_path(dir: &Path) -> Result<PathBuf, Problem> {
    let folder = world_folder(dir);
    let plain = folder != "." && folder != ".." && !folder.contains(['/', '\\', ':', '\0']);
    if !plain {
        return Err(Problem::plain(trf(
            "The server's world folder {folder} isn't inside the server's folder.",
            &[("folder", &folder)],
        )));
    }
    Ok(dir.join(folder))
}

/// Refuses while the server runs, or while its supervisor holds the folder without answering.
fn stopped(dir: &Path) -> Result<(), Problem> {
    let answered = Api::open(dir).and_then(|api| api.status());
    let running = match answered {
        Some(status) => status.running(),
        None => !super::power::supervisor_gone(dir),
    };
    if running {
        return Err(Problem::plain(tr("Stop the server first.")));
    }
    Ok(())
}

/// Moves the world aside in one step, then deletes it, so a failed delete never leaves half a
/// world where the server looks for one.
fn remove_world(dir: &Path, world: &Path) -> Result<(), Problem> {
    let failed = |e: std::io::Error| {
        Problem::plain(trf(
            "Couldn't remove the world: {error}",
            &[("error", &e.to_string())],
        ))
    };
    if !world.exists() {
        return Ok(());
    }
    let aside = dir.join(SET_ASIDE);
    let _ = fs::remove_dir_all(&aside);
    fs::rename(world, &aside).map_err(failed)?;
    fs::remove_dir_all(&aside).map_err(failed)
}

/// Moves `staged` to `world`, the old world set aside first and put back if the move fails.
pub(super) fn swap_in(dir: &Path, staged: &Path, world: &Path) -> std::io::Result<()> {
    let aside = dir.join(SET_ASIDE);
    let _ = fs::remove_dir_all(&aside);
    let had_world = world.exists();
    if had_world {
        fs::rename(world, &aside)?;
    }
    if let Err(e) = fs::rename(staged, world) {
        if had_world {
            fs::rename(&aside, world)?;
        }
        return Err(e);
    }
    // The new world is in place; an old one that won't delete is only space.
    let _ = fs::remove_dir_all(&aside);
    Ok(())
}

/// Bytes on disk of every file under `path`, links not followed.
fn size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests;
