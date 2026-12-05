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

    /// The folder's file number, which stays the same across a remount, unlike its device number.
    pub(super) fn entry(&self) -> Result<u64, MoveRefused> {
        use cap_fs_ext::MetadataExt;
        let meta = self.dir.dir_metadata();
        meta.map(|meta| meta.ino())
            .map_err(|e| MoveRefused::Io(self.path.clone(), e))
    }

    /// Refuses a folder that is no longer the one at its path, as one renamed aside while open.
    fn in_place(&self) -> Result<(), MoveRefused> {
        let held =
            Identity::of_dir(&self.dir).map_err(|e| MoveRefused::Io(self.path.clone(), e))?;
        match Identity::of(&self.path) {
            Ok(there) if there == held => Ok(()),
            _ => Err(MoveRefused::Changed(self.path.clone())),
        }
    }

    fn sync(&self) -> Result<(), MoveRefused> {
        durable::sync_open_dir(&self.dir).map_err(|e| MoveRefused::Io(self.path.clone(), e))
    }
}

/// The folders an entry moves from and to, and its own name.
type Ends<'a> = (Option<&'a Folder>, Option<&'a Folder>, &'a std::ffi::OsStr);

/// Where the default profile's entries come from and go to.
pub(super) struct Pinned {
    pub(super) root: Folder,
    pub(super) instances: Folder,
    pub(super) home: Folder,
    /// `mod-browser` in the game folder (gone once emptied) and in the profile, when entries move.
    browser: Option<(Option<Folder>, Folder)>,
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
            true => {
                let from = root.child(BROWSER, false)?;
                home.child(BROWSER, from.is_some())?.map(|to| (from, to))
            }
            false => None,
        };
        Ok(Self {
            root,
            instances,
            home,
            browser,
        })
    }

    /// The folders `entry` moves between (either missing for a `mod-browser` entry), and its name.
    fn ends<'a>(&'a self, entry: &'a Path) -> Ends<'a> {
        let name = entry.file_name().expect("an entry has a name");
        if !in_browser(entry) {
            return (Some(&self.root), Some(&self.home), name);
        }
        match &self.browser {
            Some((from, to)) => (from.as_ref(), Some(to), name),
            None => (None, None, name),
        }
    }

    /// Whether `entry` is in the game folder and in the profile's.
    pub(super) fn where_is(&self, entry: &Path) -> Result<(bool, bool), MoveRefused> {
        let (from, to, name) = self.ends(entry);
        // A folder that isn't there holds nothing: the game folder's `mod-browser` is removed
        // once the move has emptied it.
        let there =
            |folder: Option<&Folder>| match folder.map(|f| (f, f.dir.symlink_metadata(name))) {
                None => Ok(false),
                Some((_, Ok(_))) => Ok(true),
                Some((_, Err(e))) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Some((folder, Err(e))) => Err(MoveRefused::Io(folder.path.join(name), e)),
            };
        Ok((there(from)?, there(to)?))
    }

    /// Moves `entry` into the profile's folder, or back out of it.
    pub(super) fn move_entry(&self, entry: &Path, back: bool) -> std::io::Result<()> {
        let (from, to, name) = self.ends(entry);
        let (from, to) = if back { (to, from) } else { (from, to) };
        let (Some(from), Some(to)) = (from, to) else {
            return Err(std::io::ErrorKind::NotFound.into());
        };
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
            if let Some(from) = from {
                from.sync()?;
            }
            to.sync()?;
        }
        Ok(())
    }

    /// Refuses to record the move unless every folder it moved through is still at its path.
    pub(super) fn in_place(&self) -> Result<(), MoveRefused> {
        for folder in [&self.root, &self.instances, &self.home] {
            folder.in_place()?;
        }
        match &self.browser {
            Some((_, to)) => to.in_place(),
            None => Ok(()),
        }
    }

    /// Lets go of the game folder's `mod-browser`, and removes it if nothing is left in it.
    pub(super) fn release_browser(&mut self) {
        if let Some((Some(from), _)) = self.browser.take() {
            drop(from.dir);
            let _ = fs::remove_dir(&from.path);
        }
    }
}
