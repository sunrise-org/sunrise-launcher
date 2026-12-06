//! Reviewed projects that share an in-game mod ID, and the actions between their ports.
use super::model::{
    discover_v2::{compare_releases_newest_first, project_fit, CardFit, LocalFits, V2Card},
    Row,
};
use super::ui::*;
use super::*;
use crate::paint::palette;
use sunrise_launcher::browser::sunrise::v2;
use sunrise_launcher_smod::index_v2;

mod model;
mod page;
mod switch;

pub(in crate::mods) use model::preferred_port_tiles;
use model::{InstalledPort, OtherPortOption, PortAction};
use switch::other_ports_for;

#[cfg(test)]
mod tests;
