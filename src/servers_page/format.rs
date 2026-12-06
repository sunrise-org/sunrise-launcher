//! Servers page text helpers: byte sizes, uptime and a backup's date and kind for people.
use crate::i18n::{tr, trf};
use sunrise_launcher::servers::Backup;

pub(super) fn bytes(n: u64) -> String {
    match n {
        0..1_000_000 => format!("{} kB", n.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{:.1} MB", n as f64 / 1e6),
        _ => format!("{:.2} GB", n as f64 / 1e9),
    }
}

/// Whether the backup named `name` was made by hand (Back up now, or `backup` on the command
/// line) rather than by the schedule or before a change.
pub(super) fn made_by_hand(name: &str) -> bool {
    name.trim_end_matches(".zip").ends_with("-manual")
}

/// A backup's date and kind from its name (`2026-10-19_11-28-57-manual.zip`, UTC), for people.
pub(super) fn backup_label(b: &Backup) -> (String, String) {
    let stem = b.name.trim_end_matches(".zip");
    let (when, kind) = match stem.get(..19) {
        Some(when) if stem.len() > 20 => (when, &stem[20..]),
        _ => return (stem.to_string(), String::new()),
    };
    let (date, time) = when.split_once('_').unwrap_or((when, ""));
    let label = format!("{date} {} UTC", time.replace('-', ":"));
    let kind = match kind {
        "auto" => tr("Automatic").to_string(),
        "manual" => tr("Made by hand").to_string(),
        "before-update" => tr("Before an update").to_string(),
        // The World section's Reset and Replace keep the world they throw away.
        "before-reset" => tr("Before reset").to_string(),
        "before-replace" => tr("Before replacing").to_string(),
        // sunrise-server writes the tag with dashes (before-v2026-10-19-10).
        k if k.starts_with("before-v")
            && k[8..].chars().all(|c| c.is_ascii_digit() || c == '-') =>
        {
            trf(
                "Before updating to {version}",
                &[("version", &k[7..].replace('-', "."))],
            )
        }
        k if k.starts_with("before-") => {
            trf("Before updating to {version}", &[("version", &k[7..])])
        }
        k => k.to_string(),
    };
    (label, kind)
}

pub(super) fn uptime(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs / 60),
        3600..86_400 => format!("{} h {:02} min", secs / 3600, secs / 60 % 60),
        _ => format!("{} d {} h", secs / 86_400, secs / 3600 % 24),
    }
}

#[cfg(test)]
mod tests;
