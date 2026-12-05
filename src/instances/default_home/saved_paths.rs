//! Saved paths (a background picture, a server's folder) that follow the moved entries.
use super::*;
use serde_json::{Map, Value};

/// The settings fields that hold a path into the game folder.
const FIELDS: [&str; 3] = ["minecraft_dir", "server_dir", "background"];

/// Points saved paths to `entries` in `game_home` at the profile's folder; never a remote server's.
pub(super) fn follow_saved_paths(
    data: &Path,
    game_home: &Path,
    entries: &[PathBuf],
) -> Result<(), MoveRefused> {
    let roots: Vec<PathBuf> = [Some(game_home.to_owned()), game_home.canonicalize().ok()]
        .into_iter()
        .flatten()
        .collect();
    let follow = |value: &mut Value| {
        let Some(saved) = value.as_str().map(PathBuf::from) else {
            return false;
        };
        for root in &roots {
            let Some(rest) = preflight::inside(&saved, root) else {
                continue;
            };
            if entries
                .iter()
                .any(|entry| preflight::inside(&rest, entry).is_some())
            {
                let now = root.join(OWN).join(DEFAULT).join(rest);
                *value = Value::String(now.to_string_lossy().into_owned());
                return true;
            }
        }
        false
    };
    backend::update_saved_fields(data, |fields| {
        let mut changed = false;
        for key in FIELDS {
            changed |= fields.get_mut(key).is_some_and(follow);
        }
        changed
    })
    .map_err(|e| MoveRefused::Io(data.join(crate::paths::SETTINGS), e))?;
    follow_servers(&data.join("servers.json"), data, follow)
}

/// [`follow_saved_paths`] for the folders in `servers.json`, but never a remote server's.
fn follow_servers(
    path: &Path,
    data: &Path,
    follow: impl Fn(&mut Value) -> bool,
) -> Result<(), MoveRefused> {
    let _fence = backend::fence_servers(data).map_err(|e| MoveRefused::Io(path.to_owned(), e))?;
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(MoveRefused::Io(path.to_owned(), e)),
    };
    let Ok(mut servers) = serde_json::from_slice::<Vec<Value>>(&bytes) else {
        return Ok(());
    };
    let mut changed = false;
    for server in &mut servers {
        let remote = server.get("host").is_some_and(|host| !host.is_null());
        if let Some(dir) = server.get_mut("dir").filter(|_| !remote) {
            changed |= follow(dir);
        }
    }
    if changed {
        let bytes = serde_json::to_vec_pretty(&servers).expect("a JSON value serializes");
        durable::replace(data, path, &bytes).map_err(|e| MoveRefused::Io(path.to_owned(), e))?;
    }
    Ok(())
}

/// Keeps in `saving` each saved path that `saved` holds as the move followed it: a window that
/// read its settings before another process moved the files must not write the old paths back.
pub(crate) fn keep_followed_paths(saving: &mut Map<String, Value>, saved: &Map<String, Value>) {
    let path = |fields: &Map<String, Value>, key| fields.get(key)?.as_str().map(PathBuf::from);
    for key in FIELDS {
        let (Some(stale), Some(now)) = (path(saving, key), path(saved, key)) else {
            continue;
        };
        let followed = stale.ancestors().skip(1).any(|root| {
            stale
                .strip_prefix(root)
                .is_ok_and(|rest| now == root.join(OWN).join(DEFAULT).join(rest))
        });
        if followed {
            saving.insert(key.into(), saved[key].clone());
        }
    }
}
