//! The rows of the Players section's lists: each player's face, name, whether they are online or
//! when they were last seen, and what can be done about them.
use super::*;
use crate::widgets::chip::{tag, Kind};
use std::time::SystemTime;

/// A ban, as `banned-players.json` keeps it.
pub(super) struct Ban {
    pub(super) name: String,
    pub(super) uuid: String,
    pub(super) since: Option<SystemTime>,
}

/// A row of the whitelist or the operators.
#[derive(Debug, PartialEq)]
pub(super) struct Person {
    pub(super) name: String,
    pub(super) uuid: String,
    pub(super) op: bool,
    /// On the whitelist.
    pub(super) listed: bool,
    pub(super) online: bool,
}

/// The server's lists and who is on it now, read once a frame.
pub(super) struct Lists {
    pub(super) whitelist: Vec<(String, String)>,
    pub(super) ops: Vec<(String, String)>,
    pub(super) banned: Vec<Ban>,
    /// The players online, by name and UUID: none while the server is stopped.
    pub(super) online: Vec<(String, String)>,
    /// The world's folder, where the game saves each player's data.
    pub(super) world: PathBuf,
}

/// When a ban was made, from `banned-players.json`'s `created` ("2026-11-02 10:00:00 +0000").
pub(super) fn ban_time(created: &str) -> Option<SystemTime> {
    chrono::DateTime::parse_from_str(created.trim(), "%Y-%m-%d %H:%M:%S %z")
        .ok()
        .map(SystemTime::from)
}

fn read_bans(dir: &Path) -> Vec<Ban> {
    std::fs::read_to_string(dir.join(PlayersTab::Banned.file()))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| {
            Some(Ban {
                name: e["name"].as_str()?.to_string(),
                uuid: e["uuid"].as_str().unwrap_or_default().to_string(),
                since: e["created"].as_str().and_then(ban_time),
            })
        })
        .collect()
}

impl Lists {
    pub(super) fn read(dir: &Path, status: &Status) -> Self {
        let online = if status.running() {
            status
                .players
                .iter()
                .map(|p| (p.name.clone(), p.uuid.clone()))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            whitelist: servers::entries(dir, PlayersTab::Whitelist.file()),
            ops: servers::entries(dir, PlayersTab::Operators.file()),
            banned: read_bans(dir),
            online,
            world: dir.join(servers::world::world_folder(dir)),
        }
    }

    pub(super) fn count(&self, tab: PlayersTab) -> usize {
        match tab {
            PlayersTab::Whitelist => self.whitelist.len(),
            PlayersTab::Operators => self.ops.len(),
            PlayersTab::Banned => self.banned.len(),
        }
    }

    /// The whitelist's or the operators' rows, in the list's order. A name the list has no UUID
    /// for takes the one the server reports while they are online.
    pub(super) fn people(&self, tab: PlayersTab) -> Vec<Person> {
        let has = |list: &[(String, String)], name: &str| {
            list.iter().any(|(n, _)| n.eq_ignore_ascii_case(name))
        };
        let list = match tab {
            PlayersTab::Operators => &self.ops,
            _ => &self.whitelist,
        };
        list.iter()
            .map(|(name, uuid)| {
                let now = self
                    .online
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(name));
                let uuid = match now {
                    Some((_, u)) if uuid.is_empty() => u.clone(),
                    _ => uuid.clone(),
                };
                Person {
                    name: name.clone(),
                    uuid,
                    op: has(&self.ops, name),
                    listed: has(&self.whitelist, name),
                    online: now.is_some(),
                }
            })
            .collect()
    }
}

/// A row: the face, the name (with what it is beside it) over a line about them, and the
/// actions at the end, over a hairline.
fn person_row(face: Div, name: String, op: bool, about: Div, actions: Div) -> Div {
    let p = palette();
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(52.))
        .py(px(8.))
        .border_b_1()
        .border_color(rgb(p.divider))
        .child(face)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child(crate::selectable::selectable(name)),
                        )
                        .children(op.then(|| tag(tr("Operator"), Kind::Sunrise))),
                )
                .child(about.text_size(px(13.))),
        )
        .child(actions.flex_none().flex().items_center().gap(px(8.)))
}

impl Launcher {
    fn list_face(&mut self, uuid: &str) -> Div {
        if uuid.is_empty() {
            div().flex_none().size(px(30.))
        } else {
            self.head(uuid, 30.)
        }
    }

    /// The open list's rows, or a quiet line when it has no one.
    pub(super) fn player_list(
        &mut self,
        lists: &Lists,
        tab: PlayersTab,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = match tab {
            PlayersTab::Banned => self.ban_rows(lists, cx),
            _ => self.people_rows(lists, tab, cx),
        };
        if rows.is_empty() {
            return div()
                .flex()
                .justify_center()
                .py(px(36.))
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(tr(tab.empty())));
        }
        div().flex().flex_col().children(rows)
    }

    /// What the line under a name says: Online, or when they were last on.
    fn about(person: &Person, tab: PlayersTab, only_added: bool, world: &Path) -> Div {
        let p = palette();
        let (text, color) = if person.online {
            (tr("Online").to_string(), p.success)
        } else if tab == PlayersTab::Operators && !person.listed && only_added {
            (
                tr("Operator (not on the list: can join anyway)").to_string(),
                p.muted,
            )
        } else {
            let seen = servers::last_seen(world, &person.uuid).map(crate::worlds_page::ago);
            let text = match seen {
                Some(when) => trf("Last seen {when}", &[("when", &when)]),
                None => tr("Hasn't joined yet").to_string(),
            };
            (text, p.muted)
        };
        div()
            .text_color(rgb(color))
            .child(crate::selectable::selectable(text))
    }

    fn people_rows(&mut self, lists: &Lists, tab: PlayersTab, cx: &mut Context<Self>) -> Vec<Div> {
        let only_added = self
            .servers
            .shown("server", "whitelist")
            .parse::<bool>()
            .unwrap_or(true);
        let idle = self.servers.busy.is_none();
        let mut rows = Vec::new();
        for (i, person) in lists.people(tab).into_iter().enumerate() {
            let about = Self::about(&person, tab, only_added, &lists.world);
            let mut actions = self.host_player_actions(
                "host-player",
                i,
                &person.name,
                person.op,
                person.online,
                cx,
            );
            if tab == PlayersTab::Whitelist {
                actions = actions.child(self.remove_button(i, &person.name, idle, cx));
            }
            let face = self.list_face(&person.uuid);
            rows.push(person_row(face, person.name, person.op, about, actions));
        }
        rows
    }

    /// The × that takes a name off the whitelist.
    fn remove_button(&self, i: usize, name: &str, idle: bool, cx: &mut Context<Self>) -> Div {
        let look = Look::new(Style::Ghost, Size::Small)
            .icon("cancel-01")
            .disabled(!idle);
        let id = ElementId::named_usize("host-player-remove", i);
        let gone = name.to_string();
        let b = crate::widgets::button::icon_only(id, look)
            .tooltip(crate::widgets::tooltip::tip(tr("Remove from the list")));
        let b = if idle {
            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.server_command(
                    crate::i18n::tr_key("Updating the list"),
                    vec!["whitelist".into(), "remove".into(), gone.clone()],
                );
                cx.notify();
            }))
        } else {
            b
        };
        div().child(b)
    }

    fn ban_rows(&mut self, lists: &Lists, cx: &mut Context<Self>) -> Vec<Div> {
        let idle = self.servers.busy.is_none();
        let mut rows = Vec::new();
        for (i, ban) in lists.banned.iter().enumerate() {
            let when = ban.since.map_or_else(
                || tr("Banned").to_string(),
                |t| trf("Banned {when}", &[("when", &crate::worlds_page::ago(t))]),
            );
            let about = div()
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(when));
            let pardon = ban.name.clone();
            let id = ElementId::named_usize("host-player-unban", i);
            let unban = small_button(id, tr("Unban"), idle, cx, move |this| {
                this.server_command(
                    crate::i18n::tr_key("Unbanning a player"),
                    vec!["pardon".into(), pardon.clone()],
                );
            });
            let face = self.list_face(&ban.uuid);
            rows.push(person_row(
                face,
                ban.name.clone(),
                false,
                about,
                div().child(unban),
            ));
        }
        rows
    }
}
