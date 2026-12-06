//! The Overview's "Players online": who is on now, each with their face, name, whether they are an
//! operator and their ping, and the same Make operator, Kick and Ban as on Players. Under them who
//! can join, which opens Players.
use super::super::*;
use super::{pane, text_link};
use crate::widgets::chip::{tag, Kind};

impl Launcher {
    pub(in super::super) fn host_players_online(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let on = status.running();
        let count = on.then(|| match status.max_players {
            Some(max) => format!("{}/{max}", status.players.len()),
            None => status.players.len().to_string(),
        });
        let mut card = pane(tr("Players online"), count);
        if !on || status.players.is_empty() {
            card = card.child(self.host_no_players(dir, status));
        } else {
            let ops = servers::names(dir, "ops.json");
            for (i, player) in status.players.clone().into_iter().enumerate() {
                let op = ops.iter().any(|o| o.eq_ignore_ascii_case(&player.name));
                card = card.child(self.host_online_row(i, player, op, cx));
            }
        }
        card.child(self.host_who_can_join_line(cx))
    }

    /// In place of the list when nobody is on: why, and for a server that has never run, what
    /// to do first.
    fn host_no_players(&self, dir: &Path, status: &Status) -> Div {
        // On its way up or down the header says so: nobody is on either way.
        let text = match status.phase.as_str() {
            "running" | "starting" | "restarting" | "stopping" => {
                tr("No players online").to_string()
            }
            "stopped" if !self.host_world_folder(dir).1 => trf(
                "{name} is ready. Press Start, then give your friends the address.",
                &[("name", &self.hosted_title())],
            ),
            "stopped" => tr("Offline").to_string(),
            _ => tr("Status unknown").to_string(),
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .min_h(px(112.))
            .px(px(12.))
            .border_t_1()
            .border_color(rgb(palette().divider))
            .text_size(px(tokens::BODY))
            .text_color(rgb(palette().muted))
            .child(crate::selectable::selectable(text))
    }

    /// One player on now: face, name, Operator, ping, then their actions at the right.
    fn host_online_row(
        &mut self,
        i: usize,
        player: servers::Player,
        op: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette();
        let face = self.head(&player.uuid, 30.);
        let actions = self.host_player_actions("host-online", i, &player.name, op, true, cx);
        let ping = player.ping.map(|ms| {
            // Named by the row: two players can share a ping.
            crate::selectable::Selectable::styled(
                ("host-online-ping", i),
                gpui::StyledText::new(trf("{value} ms", &[("value", &ms.to_string())])),
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .min_h(px(52.))
            .py(px(8.))
            .border_t_1()
            .border_color(rgb(p.divider))
            .text_size(px(tokens::BODY))
            .child(face)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(crate::selectable::selectable(player.name)),
            )
            .children(op.then(|| tag(tr("Operator"), Kind::Sunrise)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(tokens::SMALL))
                    .text_color(rgb(p.muted))
                    .children(ping),
            )
            .child(actions)
    }

    /// "Who can join: Only players you add", the link opening Players, where it is chosen.
    fn host_who_can_join_line(&self, cx: &mut Context<Self>) -> Div {
        let only_added = self
            .servers
            .shown("server", "whitelist")
            .parse::<bool>()
            .unwrap_or(true);
        let who = tr(if only_added {
            "Only players you add"
        } else {
            "Anyone with the address"
        });
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(palette().divider))
            .text_size(px(tokens::LABEL))
            .child(
                div()
                    .text_color(rgb(palette().muted))
                    .child(crate::selectable::selectable(tr("Who can join:"))),
            )
            .child(text_link("host-who-can-join-link", who, cx, |this| {
                // Leaving the Overview stops a public address lookup it started.
                this.servers.reset_public_lookup();
                this.servers.tab = Tab::Players;
            }))
    }
}
