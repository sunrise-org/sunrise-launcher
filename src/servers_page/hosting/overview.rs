//! The server page's Overview: its facts as flat rows (the address to share, the players, the
//! tick rate, tick time and memory), who is online now, sharing it over Tailscale, and its
//! console.
use super::widgets::*;
use super::*;

impl Launcher {
    pub(super) fn host_overview(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let name_width = if self.host_compact() { 140. } else { 200. };
        let (listener, saved) = self.servers.share_address(status);
        let (mut facts, notes) = self.host_address_rows(listener, saved, status, name_width, cx);
        let on = status.running();
        let dash = || "–".to_string();
        let players = if on {
            trf(
                "{online} of {max}",
                &[
                    (
                        "online",
                        &crate::join::group_digits(status.players.len() as u64),
                    ),
                    (
                        "max",
                        &crate::join::group_digits(status.max_players.unwrap_or(0)),
                    ),
                ],
            )
        } else {
            dash()
        };
        let tps = status
            .tps
            .filter(|_| on)
            .map_or_else(dash, |v| format!("{v:.1}"));
        let tick = status.mspt.filter(|_| on).map_or_else(dash, |v| {
            trf("{value} ms", &[("value", &format!("{v:.1}"))])
        });
        let memory = status.ram_bytes.filter(|_| on).map_or_else(dash, |b| {
            trf(
                "{value} GB",
                &[("value", &format!("{:.1}", b as f64 / 1e9))],
            )
        });
        for (name, value) in [
            (crate::i18n::tr_key("Players"), players),
            (crate::i18n::tr_key("TPS of 20"), tps),
            (crate::i18n::tr_key("Tick time"), tick),
            (crate::i18n::tr_key("Memory"), memory),
        ] {
            facts.push(fact(tr(name), value, name_width));
        }
        let online = self.host_online_now(dir, status);
        let sharing = self.hosting_share(listener, cx);
        let console = self.host_console(on, cx);
        div()
            .flex()
            .flex_col()
            .children(facts)
            .child(notes)
            .child(sub_head(tr("Online now")))
            .child(online)
            .child(div().pt(px(24.)).child(sharing))
            .child(div().pt(px(6.)).child(console))
    }

    /// Who is playing now: each player's face, name, and whether they are an operator and their
    /// ping, on hairline rows. Kicking, banning and operators are on Players.
    fn host_online_now(&mut self, dir: &Path, status: &Status) -> Div {
        if status.players.is_empty() {
            return flat_note(tr(if status.running() {
                "Nobody is playing right now."
            } else {
                "The server is stopped."
            }));
        }
        let ops = servers::names(dir, "ops.json");
        let mut list = Vec::new();
        for p in status.players.clone() {
            let op = ops.iter().any(|o| o.eq_ignore_ascii_case(&p.name));
            let ping = p
                .ping
                .map(|ms| trf("{ms} ms ping", &[("ms", &ms.to_string())]));
            let about = match (op, ping) {
                (true, Some(ping)) => Some(trf("Operator · {ping}", &[("ping", &ping)])),
                (true, None) => Some(tr("Operator").to_string()),
                (false, ping) => ping,
            };
            let face = self.head(&p.uuid, 32.);
            list.push(Self::host_person(p.name, about, face, div()));
        }
        rows(list)
    }
}
