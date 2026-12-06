//! Hosting lists the servers this computer hosts and opens each server's management page.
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
