//! A server's settings, in groups as the board lays them out (Server, Game, Running, Version),
//! and deleting it.
use super::widgets::*;
use super::*;

mod groups;
pub(super) mod rows;

use rows::{group, group_head, setting_row};

impl Launcher {
    pub(super) fn host_settings(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        if self.servers.config.is_none() {
            return self.host_settings_unread(status, cx);
        }
        // Opening a server forgets the message and port typed for the last one; the name goes
        // with them.
        let opened = !self.servers.texts.contains_key(&Field::Motd);
        self.sync_name_field(opened);
        for (field, key) in [(Field::Motd, "motd"), (Field::Port, "port")] {
            if !self.servers.has_focus(field) && !self.servers.texts.contains_key(&field) {
                let value = self.servers.shown("server", key);
                self.servers.text(field).set(value);
            }
        }
        let server = self.host_settings_server(cx);
        let game = self.host_settings_game(status.running(), cx);
        let running = self.host_settings_running(cx);
        let version = self.host_updates(status, cx);
        let delete = group(vec![self.host_delete(status, cx)]);
        div()
            .flex()
            .flex_col()
            .max_w(px(880.))
            .child(group_head(tr("Server")).mt(px(0.)))
            .child(server)
            .child(group_head(tr("Game")))
            .child(game)
            .child(group_head(tr("Running")))
            .child(running)
            .child(group_head(tr("Version")))
            .child(version)
            .child(group_head(tr("Delete")))
            .child(delete)
    }

    /// Settings that couldn't be read: why, and what still works without them. A server too old
    /// for `config` still updates and deletes from here, which is where its Backups note sends
    /// the player.
    fn host_settings_unread(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        if servers::program().is_none() {
            return hint(tr(
                "The server programs aren't set up yet: create a server, or press Prepare on its page.",
            ));
        }
        if !self.older_sunrise() {
            return flat_note(tr("Reading the settings…"));
        }
        let version = self.host_updates(status, cx);
        let delete = group(vec![self.host_delete(status, cx)]);
        div()
            .flex()
            .flex_col()
            .max_w(px(880.))
            .child(hint(tr(
                "This server's Sunrise is too old to show its settings here. Update it below, then they appear.",
            )))
            .child(group_head(tr("Version")))
            .child(version)
            .child(group_head(tr("Delete")))
            .child(delete)
    }

    /// The open server's name in the launcher's list.
    fn open_name(&self) -> Option<String> {
        self.servers
            .list
            .iter()
            .find(|entry| Some(&entry.dir) == self.servers.open.as_ref())
            .map(|entry| entry.name.clone())
    }

    /// Puts the server's name in its field, unless it is being typed in.
    fn sync_name_field(&mut self, opened: bool) {
        let Some(name) = self.open_name() else {
            return;
        };
        let typing = self.servers.has_focus(Field::ServerName) && !opened;
        if !typing && self.servers.value(Field::ServerName) != name {
            self.servers.text(Field::ServerName).set(name);
        }
    }

    /// The name field: the name saves as it is typed, as the other settings do. Keys come up
    /// here after the field has taken them.
    fn host_name_field(&mut self, cx: &mut Context<Self>) -> Div {
        div().child(self.host_field(Field::ServerName, tr("Server name"), 220., cx))
    }

    /// Gives the open server the typed name in the list (its folder keeps its own). An empty
    /// name waits for the next key.
    pub(in crate::servers_page) fn rename_as_typed(&mut self) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let typed = self.servers.value(Field::ServerName).trim().to_string();
        if typed.is_empty() || Some(&typed) == self.open_name().as_ref() {
            return;
        }
        match servers::rename(&dir, &typed) {
            Ok(()) => {
                self.servers.list = servers::list();
                self.side_servers = self.servers.list.clone();
            }
            Err(e) => self.servers.problem = Some(Problem::plain(e)),
        }
    }

    fn host_delete(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        let name = self.open_name().unwrap_or_default();
        let ready = !status.running()
            && self.servers.busy.is_none()
            && self.servers.applying.is_none()
            && self.servers.queued.is_empty()
            && self.servers.service == Some(false);
        let wait = if status.running() {
            Some("Stop the server before deleting it.")
        } else if self.servers.service == Some(true) {
            Some("Turn off running in the background before deleting it.")
        } else if !ready {
            Some("Wait for the current operation to finish.")
        } else {
            None
        };
        let about = tr("Moves its worlds, settings and backups to the trash.");
        // The same question as the card menu's Delete…: it goes to the trash, so Move to trash
        // in a dialog is all it takes.
        let dir = self.servers.open.clone();
        let delete = self.host_action(
            crate::widgets::button::Style::Danger,
            "host-delete",
            tr("Delete server…"),
            ready,
            cx,
            move |this, _| {
                if let Some(dir) = dir.clone() {
                    this.servers.dialog = Some(crate::servers_page::state::HostDialog::Delete {
                        dir,
                        name: name.clone(),
                    });
                }
            },
        );
        setting_row(
            tr("Delete server"),
            false,
            match wait {
                Some(why) => format!("{about} {}", tr(why)),
                None => about.to_string(),
            },
            div().child(delete),
        )
    }
}
