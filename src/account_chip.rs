//! Who plays, at the top right: the account chip and the menu under it.
//!
//! The chip shows the selected Microsoft account (its face, its name); signed out, the same spot
//! is Microsoft's own "Sign in with Microsoft". The menu is Umut's switcher: every account signed
//! in here with its face, one click to play as another, and the ways to add one and to manage
//! them, so changing who plays is no trip to Settings.
//!
//! The menu is a sheet (`Sheet::AccountMenu`), so the frame's one rule for layers holds it: it
//! takes the keyboard, Tab and the arrow keys stay inside it, Escape or a press outside closes it and the keyboard
//! goes back to the chip. The sign-in that "Add another account" starts opens over the menu and
//! comes back to it, however it ends.
use super::*;
use crate::frame::Page;
use crate::paint::palette;
use crate::sheets::Sheet;
use crate::widgets::focus::Reach as _;
use gpui::{rgb, Pixels};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

mod menu;
mod sign_out;
pub(crate) use menu::{card as entry_card, entry_item};

/// The side of a face in the menu.
const FACE: f32 = 18.;
/// The chip is as tall as the search field and the signed-out chip beside it.
const MENU_WIDTH: f32 = 232.;
/// A menu's action row: an icon and a label, one line.
const MENU_ROW: f32 = 32.;
/// The gap between the chip and its menu, and the least the menu keeps from the window's edge.
const GAP: f32 = 6.;
const EDGE: f32 = 8.;

/// Where the chip was last painted: the menu hangs under it, wherever the frame puts it.
#[derive(Default)]
pub(crate) struct Menu {
    /// Where the account block was last painted: the menu hangs under it.
    pub(crate) chip: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where each account's row was last painted: its submenu opens level with it.
    rows: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// The account whose submenu is open.
    pub(crate) sub: Option<String>,
    /// The account row currently under the pointer, if any.
    row_hovered: Option<String>,
    /// The account submenu currently under the pointer, if any.
    sub_hovered: Option<String>,
    /// Counts the pointer's comings and goings, so a close timer started by a leave does nothing
    /// when the pointer has come back since.
    leaves: u64,
    /// The account the "Sign out?" dialog is about.
    pub(crate) signing_out: Option<String>,
}

/// One account under "Play as".
#[derive(Debug, PartialEq)]
pub(crate) struct Row {
    pub uuid: String,
    pub name: String,
    /// The game starts as this one: its row carries the tick.
    pub plays: bool,
    /// The saved session expired or needs browser sign-in again.
    pub signed_out: bool,
}

/// Every account signed in here, in the order they were added.
pub(crate) fn rows(
    accounts: &Accounts,
    auth_status: &std::collections::HashMap<String, account::session::Status>,
) -> Vec<Row> {
    accounts
        .accounts
        .iter()
        .map(|a| Row {
            uuid: a.uuid.clone(),
            name: a.name.clone(),
            plays: accounts.selected.as_deref() == Some(a.uuid.as_str()),
            signed_out: auth_status
                .get(&a.uuid)
                .is_some_and(|s| s.state == account::session::State::SignInRequired),
        })
        .collect()
}

/// What the menu can do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    PlayAs(String),
    Add,
    Manage,
    /// Signs this account in again, on the sign-in screen.
    SignInAgain(String),
    /// Puts the account's UUID on the clipboard (the row has already done that: this closes the
    /// menu and says so).
    CopyUuid(String),
    /// Makes the account the one that plays and opens the Skins page.
    ManageSkin(String),
    /// Signs the account out of this launcher.
    Remove(String),
    /// Moves the account one place up or down the list.
    MoveUp(String),
    MoveDown(String),
}

/// One action of an account's own menu, as both menus that offer it draw it.
pub(crate) struct Entry {
    pub id: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    /// Drawn in the danger colour.
    pub danger: bool,
    /// A divider goes above it.
    pub rule_before: bool,
    pub action: Action,
}

/// What an account's menu offers, in order: the chip's submenu and Settings › Account's ⋮ menu
/// both draw exactly this list, so they can't differ. `at` is the account's place among `total`.
pub(crate) fn account_entries(row: &Row, at: usize, total: usize) -> Vec<Entry> {
    let entry = |id, icon, label, action| Entry {
        id,
        icon,
        label,
        danger: false,
        rule_before: false,
        action,
    };
    let uuid = || row.uuid.clone();
    let mut list = Vec::new();
    if row.signed_out {
        list.push(entry(
            "account-sub-sign-in",
            "refresh",
            tr("Sign in again"),
            Action::SignInAgain(uuid()),
        ));
    }
    if !row.plays && !row.signed_out {
        list.push(entry(
            "account-sub-play",
            "play",
            tr("Play as this account"),
            Action::PlayAs(uuid()),
        ));
    }
    if at > 0 {
        list.push(entry(
            "account-sub-up",
            "arrow-up-01",
            tr("Move up"),
            Action::MoveUp(uuid()),
        ));
    }
    if at + 1 < total {
        list.push(entry(
            "account-sub-down",
            "arrow-down-01",
            tr("Move down"),
            Action::MoveDown(uuid()),
        ));
    }
    list.push(entry(
        "account-sub-copy",
        "copy-01",
        tr("Copy UUID"),
        Action::CopyUuid(uuid()),
    ));
    list.push(entry(
        "account-sub-skin",
        "t-shirt",
        tr("Manage skin…"),
        Action::ManageSkin(uuid()),
    ));
    list.push(Entry {
        danger: true,
        rule_before: true,
        ..entry(
            "account-sub-remove",
            "delete-02",
            tr("Sign out"),
            Action::Remove(uuid()),
        )
    });
    list
}

/// The sheet left open by `action`. Adding an account keeps the menu: the sign-in opens over it
/// and gives way to it again. Everything else closes it, which hands the keyboard back to the
/// chip.
pub(crate) fn sheet_after(action: &Action) -> Option<Sheet> {
    matches!(action, Action::Add).then_some(Sheet::AccountMenu)
}

/// Whether the menu is drawn: it is open, and no sign-in is over it.
pub(crate) fn shows(sheet: Option<Sheet>, signing_in: bool) -> bool {
    sheet == Some(Sheet::AccountMenu) && !signing_in
}

/// The sign-in screen's title. With accounts already here, a sign-in that renews none of them
/// adds one; otherwise it says what the sign-in is for (`install`: a mod, a pack or a build).
pub(crate) fn sign_in_title(again: bool, signed_in: usize, install: bool) -> &'static str {
    crate::i18n::tr_key(if signed_in > 0 && !again {
        "Add a Microsoft account"
    } else if install {
        "Sign in to install"
    } else {
        "Sign in to play"
    })
}

/// Where the menu goes: its top, and its left edge. Under the account at the sidebar's top, flush
/// with its left edge, and never past the window's right edge.
pub(crate) fn place(chip: Option<Bounds<Pixels>>, window_width: f32) -> (f32, f32) {
    let most = (window_width - MENU_WIDTH - EDGE).max(EDGE);
    match chip {
        Some(chip) => (
            f32::from(chip.bottom()) + GAP,
            f32::from(chip.left()).clamp(EDGE, most),
        ),
        None => (EDGE + 36. + GAP, EDGE),
    }
}

impl Launcher {
    fn face(&self, uuid: &str, size: f32) -> Div {
        div()
            .flex_none()
            .rounded(crate::tokens::r(crate::tokens::R_SMALL))
            .overflow_hidden()
            .child(
                self.profile_heads
                    .draw(Some(uuid), size, self.scale, &self.theme),
            )
    }

    /// Does what a row of an account's menu says; the UUID goes on the clipboard first.
    pub(crate) fn account_entry(&mut self, action: Action, cx: &mut Context<Self>) {
        if let Action::CopyUuid(uuid) = &action {
            crate::selectable::clipboard::copy_to_clipboard(
                cx,
                gpui::ClipboardItem::new_string(uuid.clone()),
            );
        }
        self.account_action(action);
    }

    /// Does what a row of the menu says.
    pub(crate) fn account_action(&mut self, action: Action) {
        // Who plays is settled while a game starts: the menu stays, and says so.
        let locked_by = match &action {
            Action::PlayAs(_) | Action::Add => true,
            // Making it the player is what switches; the account that plays already is no switch.
            Action::ManageSkin(uuid) => self.accounts.selected.as_deref() != Some(uuid.as_str()),
            _ => false,
        };
        if locked_by && self.account_locked() {
            self.say_account_locked();
            return;
        }
        self.ui.sheet = sheet_after(&action);
        match action {
            Action::PlayAs(uuid) => self.play_as(&uuid),
            Action::Add => {
                self.cancel_sign_in();
                self.sign_in_to_play();
            }
            Action::Manage => {
                self.open_account_settings();
                self.navigate(Page::Settings);
            }
            Action::SignInAgain(uuid) => self.re_sign_in(&uuid),
            Action::CopyUuid(uuid) => crate::toast::copied(&uuid),
            Action::ManageSkin(uuid) => {
                if self.accounts.selected.as_deref() != Some(uuid.as_str()) {
                    self.play_as(&uuid);
                }
                self.navigate(Page::Skins);
            }
            Action::Remove(uuid) => self.ask_to_sign_out(&uuid),
            Action::MoveUp(uuid) => self.move_account(&uuid, -1),
            Action::MoveDown(uuid) => self.move_account(&uuid, 1),
        }
    }
}

#[cfg(test)]
mod tests;
