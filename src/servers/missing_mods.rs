//! A world saved with mods the server doesn't have. The game refuses to open it rather than remove
//! those mods' blocks for good (sunrise-org/sunrise's docs/hosting.md, "Worlds saved with mods that
//! are gone"), and the supervisor would start it again and again to the same refusal. The engine
//! gives no reason in its status or its exit code (2, as for a bad command line), only its log,
//! which it always writes in English: its lines are read here, never the launcher's own text.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The refusal's heading, before one line per mod.
const HEADING: &str = "Mods are missing";
/// The refusal's last line, which names the switch.
const SWITCH: &str = "under [missing_mods] in server.toml";
/// What each mod's line says after the mod's id.
const SAVED_WITH: &str = " (saved with ";
/// The game opening the world anyway, as the switch lets it.
const OPENED_ANYWAY: &str = "Opening the world anyway";

/// What a log line says, without the time and thread in front of it.
fn message(line: &str) -> &str {
    line.split_once("]: ").map_or(line, |(_, said)| said).trim()
}

/// The mods the game last refused to open the world without, in the order it named them; None
/// when its log, oldest line first, holds no refusal that a later start went past.
pub fn refused<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<Vec<String>> {
    let lines: Vec<&str> = lines.into_iter().collect();
    let end = lines.iter().rposition(|l| message(l).contains(SWITCH))?;
    let later = &lines[end + 1..];
    if later
        .iter()
        .any(|l| network::startup_done(l) || message(l).starts_with(OPENED_ANYWAY))
    {
        return None;
    }
    let start = lines[..end]
        .iter()
        .rposition(|l| message(l) == HEADING)
        .map_or(end, |at| at + 1);
    let mut mods: Vec<String> = Vec::new();
    for line in &lines[start..end] {
        if let Some((id, _)) = message(line).split_once(SAVED_WITH) {
            if !id.is_empty() && !mods.iter().any(|m| m == id) {
                mods.push(id.to_string());
            }
        }
    }
    Some(mods)
}

/// The problem a refusal is, with the fix that opens the world anyway.
pub fn problem(mods: &[String]) -> Problem {
    let message = if mods.is_empty() {
        tr("This world needs mods the server doesn't have.").to_string()
    } else {
        trf(
            "This world needs mods the server doesn't have: {mods}.",
            &[("mods", &mods.join(", "))],
        )
    };
    Problem {
        message,
        fix: Some(Fix::OpenWithoutMods),
    }
}

/// Backs the server's world up, then lets the game open it without the missing mods: their blocks,
/// and what those hold, are removed from it when it next starts. The server must be stopped.
pub fn open_anyway(dir: &Path, log: &dyn Fn(String)) -> Result<(), Problem> {
    log(tr("Backing up the world").into());
    run_streamed(dir, &["backup", "before-missing-mods"], log)?;
    allow(dir)
}

/// Sets `allow = true` under `[missing_mods]` in the server's `server.toml`. `config set` can't:
/// it takes only the keys the file already holds, and the server leaves this section out while it
/// is off.
fn allow(dir: &Path) -> Result<(), Problem> {
    let path = dir.join("server.toml");
    let text = fs::read_to_string(&path).map_err(|e| Problem::plain(e.to_string()))?;
    let text = allowed(&text)?;
    let temporary = dir.join("server.toml.missing-mods");
    fs::write(&temporary, &text).map_err(|e| Problem::plain(e.to_string()))?;
    fs::rename(&temporary, &path).map_err(|e| Problem::plain(e.to_string()))
}

/// `text` with `allow = true` under `[missing_mods]`, its other lines (and comments) as they were.
pub(super) fn allowed(text: &str) -> Result<String, Problem> {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = |l: &str| {
        let l = l.trim_start();
        l.starts_with('[') && !l.starts_with("[[")
    };
    match lines
        .iter()
        .position(|l| l.trim_start().starts_with("[missing_mods]"))
    {
        Some(at) => {
            let end = lines[at + 1..]
                .iter()
                .position(|l| header(l))
                .map_or(lines.len(), |n| at + 1 + n);
            let key = lines[at + 1..end].iter().position(|l| {
                l.trim_start()
                    .strip_prefix("allow")
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            });
            match key {
                Some(n) => lines[at + 1 + n] = "allow = true".into(),
                None => lines.insert(at + 1, "allow = true".into()),
            }
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[missing_mods]".into());
            lines.push("allow = true".into());
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let table: toml::Table = out
        .parse()
        .map_err(|e: toml::de::Error| Problem::plain(e.to_string()))?;
    if table["missing_mods"]["allow"].as_bool() != Some(true) {
        return Err(Problem::plain(tr(
            "The server's settings couldn't be changed to open the world anyway.",
        )));
    }
    Ok(out)
}

/// Watches the supervisor's log from `since` while a start runs, and stops the server when the game
/// refuses to open the world: starting it again only refuses again. Ends when dropped.
pub(super) struct Watch {
    done: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

pub(super) fn watch(dir: &Path, since: u64) -> Watch {
    let done = Arc::new(AtomicBool::new(false));
    let (dir, ended) = (dir.to_path_buf(), done.clone());
    std::thread::spawn(move || {
        while !ended.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(500));
            let log = fs::read(dir.join("logs/supervisor.log")).unwrap_or_default();
            let new = String::from_utf8_lossy(log.get(since as usize..).unwrap_or_default());
            if refused(new.lines()).is_none() {
                continue;
            }
            // The supervisor may still be writing its endpoint: ask until it takes the stop.
            if Api::open(&dir).is_some_and(|api| api.call("POST", "/api/v1/stop", None).is_ok()) {
                return;
            }
        }
    });
    Watch { done }
}

#[cfg(test)]
mod tests;
