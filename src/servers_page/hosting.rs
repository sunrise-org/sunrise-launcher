//! Hosting in the new look: the servers this computer hosts as cards on Home's Servers tab
//! (`cards.rs`, `menu.rs`, `create.rs`), and one of them at a time on its own page with its
//! banner (`banner.rs`), sections (`sections.rs`), Overview (`overview.rs`), players, settings,
//! backups and log (`page.rs`). Every action is the Servers page's
//! own (`servers_page.rs`); only the drawing is new.
use super::*;
use crate::paint::palette;
use crate::settings::{hint, off, row};
use crate::widgets::check::switch;
use crate::widgets::choice::choices;
use gpui::rgb;

mod banner;
mod cards;
mod create;
mod menu;
mod overview;
mod page;
mod sections;
mod settings;
mod status;
mod widgets;
