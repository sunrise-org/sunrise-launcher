//! Checks before the move: nothing is replaced, no link breaks, no game has a world open.
use super::*;

/// `instances` and `instances/sunrise` in `game_home` are real folders, or missing.
pub(super) fn check_layout(game_home: &Path) -> Result<(), MoveRefused> {
    let instances = game_home.join(OWN);
    for path in [instances.clone(), instances.join(DEFAULT)] {
        match fs::symlink_metadata(&path) {
            Ok(meta) if crate::native_cache::linked(&meta) => {
                return Err(MoveRefused::Linked(path))
            }
            Ok(meta) if !meta.is_dir() => return Err(MoveRefused::NotFolder(path)),
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(MoveRefused::Io(path, e)),
        }
    }
    Ok(())
}

/// Refuses a move into a filled profile folder or one with a link that would break.
pub(super) fn check_destination(root: &Path, entries: &[PathBuf]) -> Result<(), MoveRefused> {
    check_layout(root)?;
    let home = root.join(OWN).join(DEFAULT);
    if filled(&home)? {
        return Err(MoveRefused::Occupied(home));
    }
    check_entries(root, entries)
}

/// Refuses an entry with a link that would break once it moves.
pub(super) fn check_entries(root: &Path, entries: &[PathBuf]) -> Result<(), MoveRefused> {
    check_layout(root)?;
    entries
        .iter()
        .try_for_each(|entry| check_links(root, entries, entry))
}

/// Whether `home` holds anything but an empty `mod-browser`, as an undone move can leave it.
fn filled(home: &Path) -> Result<bool, MoveRefused> {
    let names = |dir: &Path| -> Result<Vec<std::ffi::OsString>, MoveRefused> {
        match fs::read_dir(dir) {
            Ok(inside) => inside
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect::<Result<_, _>>()
                .map_err(|e| MoveRefused::Io(dir.to_owned(), e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(MoveRefused::Io(dir.to_owned(), e)),
        }
    };
    Ok(match names(home)?.as_slice() {
        [] => false,
        [only]
            if only == BROWSER
                && fs::symlink_metadata(home.join(BROWSER)).is_ok_and(|m| m.is_dir()) =>
        {
            !names(&home.join(BROWSER))?.is_empty()
        }
        _ => true,
    })
}

/// Refuses a link in `entry` that would point elsewhere once the entry is two folders deeper.
fn check_links(root: &Path, entries: &[PathBuf], entry: &Path) -> Result<(), MoveRefused> {
    let top = root.join(entry);
    let mut pending = vec![top.clone()];
    while let Some(path) = pending.pop() {
        let meta = fs::symlink_metadata(&path).map_err(|e| MoveRefused::Io(path.clone(), e))?;
        if crate::native_cache::linked(&meta) {
            let target = fs::read_link(&path).map_err(|e| MoveRefused::Io(path.clone(), e))?;
            let breaks = if target.is_absolute() {
                inside(&target, root)
                    .is_some_and(|rest| entries.iter().any(|e| rest.starts_with(e)))
            } else {
                let from = path.parent().expect("inside the game folder");
                path == top || inside(&lexical(&from.join(&target)), &top).is_none()
            };
            if breaks {
                return Err(MoveRefused::Linked(path));
            }
        } else if meta.is_dir() {
            for child in fs::read_dir(&path).map_err(|e| MoveRefused::Io(path.clone(), e))? {
                pending.push(child.map_err(|e| MoveRefused::Io(path.clone(), e))?.path());
            }
        }
    }
    Ok(())
}

/// `path` with `.` and `..` worked out by name, as the system follows a link's target.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => (),
            std::path::Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// What follows `base` in `path`, comparing names as the platform's file system does.
pub(super) fn inside(path: &Path, base: &Path) -> Option<PathBuf> {
    let insensitive = cfg!(any(windows, target_os = "macos"));
    let mut rest = path.components();
    for part in base.components() {
        let theirs = rest.next()?;
        let same = match insensitive {
            true => folded(theirs.as_os_str()).is_some_and(|t| Some(t) == folded(part.as_os_str())),
            false => theirs == part,
        };
        if !same {
            return None;
        }
    }
    Some(rest.collect())
}

/// Locks each world in `homes`' `saves` as the game does, held so no game opens one meanwhile.
pub(super) fn claim_worlds(homes: &[&Path]) -> Result<Vec<fs::File>, MoveRefused> {
    let mut held = Vec::new();
    for home in homes {
        let saves = home.join("saves");
        let worlds = match fs::read_dir(&saves) {
            Ok(worlds) => worlds,
            // No folder there: no worlds, and the layout check says what is wrong with it.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                continue
            }
            Err(e) => return Err(MoveRefused::Io(saves, e)),
        };
        for world in worlds {
            let world = world.map_err(|e| MoveRefused::Io(saves.clone(), e))?.path();
            let folder = fs::symlink_metadata(&world)
                .is_ok_and(|meta| meta.is_dir() && !crate::native_cache::linked(&meta));
            if !folder {
                continue;
            }
            if let Some(lock) = claim_world(&world)? {
                held.push(lock);
            }
        }
    }
    Ok(held)
}

/// The lock on `world`'s `session.lock`, if it has one; never makes one.
fn claim_world(world: &Path) -> Result<Option<fs::File>, MoveRefused> {
    let path = world.join(crate::worlds::LOCK);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() && !crate::native_cache::linked(&meta) => (),
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(MoveRefused::Io(path, e)),
    }
    let file = match fs::File::options().read(true).write(true).open(&path) {
        Ok(file) => file,
        // A sharing violation: the game opened it for itself alone.
        #[cfg(windows)]
        Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => {
            return Err(MoveRefused::Playing(world.to_owned()))
        }
        Err(e) => return Err(MoveRefused::Io(path, e)),
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Err(MoveRefused::Playing(world.to_owned())),
        Err(fs::TryLockError::Error(e)) => Err(MoveRefused::Io(path, e)),
    }
}
