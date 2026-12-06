use super::*;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// Which project currently provides an in-game mod ID on the selected profile.
pub(super) struct InstalledPort {
    pub(super) project_id: String,
    pub(super) version: String,
    pub(super) repo: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PortAction {
    Installed,
    Switch(PortSwitch),
    Install,
    Unavailable,
}

pub(super) struct OtherPortOption {
    pub(super) project_id: String,
    pub(super) publisher_repo: String,
    pub(super) version: String,
    pub(super) fit: CardFit,
    pub(super) action: PortAction,
}

/// The representative card index and number of other reviewed ports for each matching mod.
/// A match from any port can bring its mod into the results.
pub(in crate::mods) fn preferred_port_tiles(
    cards: &[V2Card],
    matching: &[usize],
    installed: &HashSet<&str>,
) -> HashMap<usize, usize> {
    let mut by_mod: HashMap<_, _> = matching
        .iter()
        .map(|&i| (cards[i].mod_id_lc.as_str(), (i, 0usize)))
        .collect();
    for (i, card) in cards.iter().enumerate() {
        let Some((best, available)) = by_mod.get_mut(card.mod_id_lc.as_str()) else {
            continue;
        };
        *available += usize::from(!matches!(card.fit, CardFit::Revoked(_)));
        if port_rank(card, installed) > port_rank(&cards[*best], installed) {
            *best = i;
        }
    }
    by_mod
        .into_values()
        .map(|(i, available)| {
            let displayed = usize::from(!matches!(cards[i].fit, CardFit::Revoked(_)));
            (i, available - displayed)
        })
        .collect()
}

fn port_rank<'a>(
    card: &'a V2Card,
    installed: &HashSet<&str>,
) -> (bool, bool, bool, Option<u64>, &'a str, Reverse<&'a str>) {
    (
        installed.contains(card.id.as_str()) || installed.contains(card.slug_lc.as_str()),
        !matches!(card.fit, CardFit::Revoked(_)),
        card.fit.fits(),
        card.downloads,
        &card.updated,
        Reverse(&card.id),
    )
}
