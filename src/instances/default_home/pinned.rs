//! The move's folders, opened once without following links and held until it ends.
use super::transaction::in_browser;
use super::*;
use cap_fs_ext::DirExt;
use cap_std::{ambient_authority, fs::Dir};

/// One open folder, and the path it was opened by.
pub(super) struct Folder {
    pub(super) dir: Dir,
    pub(super) path: PathBuf,
}

impl Folder {
    fn root(path: &Path) -> Result<Self, MoveRefused> {
        let dir = Dir::open_ambient_dir(path, ambient_authority())
            .map_err(|e| MoveRefused::Io(path.to_owned(), e))?;
        Ok(Self {
            dir,
            path: path.to_owned(),
        })
    }

    /// `name` in this folder as a real folder, made first when `create` and it is missing.
    pub(super) fn child(&self, name: &str, create: bool) -> Result<Option<Self>, MoveRefused> {
        let path = self.path.join(name);
        let io = |e| MoveRefused::Io(path.clone(), e);
        match self.dir.symlink_metadata(name) {
            Ok(meta) if crate::native_cache::cap_linked(&meta) => {
                return Err(MoveRefused::Linked(path))
            }
            Ok(meta) if !meta.is_dir() => return Err(MoveRefused::NotFolder(path)),
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !create => return Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.dir.create_dir(name).map_err(io)?;
                durable::sync_open_dir(&self.dir).map_err(io)?;
            }
            Err(e) => return Err(io(e)),
        }
        let dir = self.dir.open_dir_nofollow(name).map_err(io)?;
        let meta = dir.dir_metadata().map_err(io)?;
        if crate::native_cache::cap_linked(&meta) || !meta.is_dir() {
            return Err(MoveRefused::Linked(path));
        }
        Ok(Some(Self { dir, path }))
    }

    pub(super) fn identity(&self) -> Result<Identity, MoveRefused> {
        Identity::of_dir(&self.dir).map_err(|e| MoveRefused::Io(self.path.clone(), e))
    }

    fn sync(&self) -> Result<(), MoveRefused> {
        durable::sync_open_dir(&self.dir).map_err(|e| MoveRefused::Io(self.path.clone(), e))
    }
}

/// Where the default profile's entries come from and go to.
pub(super) struct Pinned {
    pub(super) root: Folder,
    pub(super) instances: Folder,
    pub(super) home: Folder,
    /// `mod-browser` in the game folder and in the profile, when entries of it move.
    browser: Option<(Folder, Folder)>,
}

impl Pinned {
    /// Opens the move's folders, making the destination when `create`.
    pub(super) fn open(root: &Path, create: bool, browser: bool) -> Result<Self, MoveRefused> {
        let root = Folder::root(root)?;
        let missing =
            |name: &str| MoveRefused::Io(root.path.join(name), std::io::ErrorKind::NotFound.into());
        let instances = root.child(OWN, create)?.ok_or_else(|| missing(OWN))?;
        let home = instances
            .child(DEFAULT, create)?
            .ok_or_else(|| missing(DEFAULT))?;
        let browser = match browser {
            true => match root.child(BROWSER, false)? {
                Some(from) => Some((from, home.child(BROWSER, true)?.expect("made"))),
                None => None,
            },
            false => None,
        };
        Ok(Self {
            root,
            instances,
            home,
            browser,
        })
    }

    /// The folders `entry` moves between, and its own name.
    fn ends<'a>(
        &'a self,
        entry: &'a Path,
    ) -> std::io::Result<(&'a Folder, &'a Folder, &'a std::ffi::OsStr)> {
        let name = entry.file_name().expect("an entry has a name");
        if !in_browser(entry) {
            return Ok((&self.root, &self.home, name));
        }
        let (from, to) = self.browser.as_ref().ok_or(std::io::ErrorKind::NotFound)?;
        Ok((from, to, name))
    }

    /// Whether `entry` is in the game folder and in the profile's.
    pub(super) fn where_is(&self, entry: &Path) -> Result<(bool, bool), MoveRefused> {
        let (from, to, name) = self
            .ends(entry)
            .map_err(|e| MoveRefused::Io(self.root.path.join(entry), e))?;
        let there = |folder: &Folder| match folder.dir.symlink_metadata(name) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(MoveRefused::Io(folder.path.join(name), e)),
        };
        Ok((there(from)?, there(to)?))
    }

    /// Moves `entry` into the profile's folder, or back out of it.
    pub(super) fn move_entry(&self, entry: &Path, back: bool) -> std::io::Result<()> {
        let (from, to, name) = self.ends(entry)?;
        let (from, to) = if back { (to, from) } else { (from, to) };
        #[cfg(test)]
        transaction::fail_if_injected(&from.path.join(name))?;
        durable::move_new_entry_at((&from.dir, &from.path), (&to.dir, &to.path), name)
    }

    /// Flushes every folder an entry left or joined, so the renames survive a power cut.
    pub(super) fn sync(&self) -> Result<(), MoveRefused> {
        for folder in [&self.root, &self.instances, &self.home] {
            folder.sync()?;
        }
        if let Some((from, to)) = &self.browser {
            from.sync()?;
            to.sync()?;
        }
        Ok(())
    }

    /// Lets go of the game folder's `mod-browser`, and removes it if nothing is left in it.
    pub(super) fn release_browser(&mut self) {
        if let Some((from, _)) = self.browser.take() {
            drop(from.dir);
            let _ = fs::remove_dir(&from.path);
        }
    }
}
