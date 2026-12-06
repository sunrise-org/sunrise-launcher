//! Hosting lists the servers this computer hosts and opens each server's management page.
use super::*;
use crate::paint::palette;
use crate::settings::{hint, off, row};
use crate::widgets::check::switch;
use crate::widgets::choice::choices;
use gpui::rgb;

mod backups;
mod banner;
mod cards;
mod console;
mod create;
mod menu;
mod notices;
mod overview;
mod page;
pub(super) mod pick_world;
mod players;
mod sections;
mod settings;
mod status;
mod updates;
mod widgets;
mod world;

pub(super) use backups::BackupAsk;
pub(super) use console::ConsoleView;
pub(super) use players::PlayersView;
pub(super) use world::WorldView;

#[cfg(test)]
mod tests;
