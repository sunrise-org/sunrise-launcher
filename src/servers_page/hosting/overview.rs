//! The server page's Overview: the address to share (`status.rs`), who is online now
//! (`overview/players.rs`) and the server's facts (version, world, uptime, tick rate and memory).
//! The console is its own section (`console.rs`).
use super::*;

mod players;

/// How wide the name column of the Server card is.
const FACT_NAME_W: f32 = 96.;

/// One of the Overview's cards: its title, with `aside` at the right of it (the players' count),
/// over what the caller adds.
pub(super) fn pane(title: impl Into<SharedString>, aside: Option<String>) -> Div {
    let p = palette();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .px(px(18.))
        .pt(px(4.))
        .pb(px(14.))
        .rounded(tokens::r(tokens::R_PANEL))
        .border_1()
        .border_color(palette().rule())
        .bg(palette().card())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(46.))
                .child(
                    div()
                        .text_size(px(tokens::LEAD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::selectable::selectable(title.into())),
                )
                .children(aside.map(|aside| {
                    div()
                        .text_size(px(tokens::LABEL))
                        .text_color(rgb(p.muted))
                        .child(crate::selectable::selectable(aside))
                })),
        )
}

/// A text link in a line of the Overview, which runs `action` and redraws.
pub(super) fn text_link(
    id: &'static str,
    text: impl Into<SharedString>,
    cx: &mut Context<Launcher>,
    action: impl Fn(&mut Launcher) + 'static,
) -> Stateful<Div> {
    crate::widgets::button::link(id, text)
        .text_size(px(tokens::LABEL))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            action(this);
            cx.notify();
        }))
}

/// One fact of the Server card: its name in the muted column, its value beside it.
fn server_fact(name: &'static str, value: String) -> Div {
    let p = palette();
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(42.))
        .border_t_1()
        .border_color(rgb(p.divider))
        .text_size(px(tokens::LABEL))
        .child(
            div()
                .flex_none()
                .w(px(FACT_NAME_W))
                .text_color(rgb(p.muted))
                .child(crate::selectable::selectable(tr(name))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(crate::selectable::selectable(value)),
        )
}

impl Launcher {
    pub(super) fn host_overview(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let (listener, saved) = self.servers.share_address(status);
        let address = self.host_address_card(listener, saved, status, cx);
        // Tailscale's own panel stands under the addresses: how to set it up, or once it runs,
        // inviting a friend and who on the tailnet may reach the server (its address is the
        // card's own row, not the panel's).
        let tailscale = listener
            .is_some_and(|address| !address.ip().is_loopback())
            .then(|| self.hosting_share(listener, cx));
        let players = self.host_players_online(dir, status, cx);
        let server = self.host_server_card(dir, status, cx);
        let compact = self.host_compact();
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(address)
            .children(tailscale)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .map(|d| match compact {
                        true => d.flex_col(),
                        false => d.items_start(),
                    })
                    .child(players.when(!compact, |d| d.flex_grow(1.6).flex_basis(px(0.))))
                    .child(server.when(!compact, |d| d.flex_grow(1.).flex_basis(px(0.)))),
            )
    }

    /// "Server": the build it runs, its world, and while it runs its uptime, tick rate, tick
    /// time and memory (a dash while it is stopped).
    fn host_server_card(&mut self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Div {
        let on = status.running();
        let dash = || "–".to_string();
        let version = status
            .release
            .clone()
            .or_else(|| {
                self.servers
                    .update
                    .as_ref()
                    .and_then(|u| u["installed"].as_str().map(str::to_string))
            })
            .or_else(servers::runtime_release)
            .map_or_else(dash, |release| crate::sheets::build_name(&release));
        // Named as the World section names it; its folder until the world's files are read.
        let world = self
            .host_world_name(dir, cx)
            .unwrap_or_else(|| self.host_world_folder(dir).0);
        let up = status.uptime.filter(|_| on).map_or_else(dash, uptime);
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
        let facts = [
            (crate::i18n::tr_key("Version"), version),
            (crate::i18n::tr_key("World"), world),
            (crate::i18n::tr_key("Uptime"), up),
            (crate::i18n::tr_key("TPS"), tps),
            (crate::i18n::tr_key("Tick time"), tick),
            (crate::i18n::tr_key("Memory"), memory),
        ];
        pane(tr("Server"), None)
            .pb(px(4.))
            .children(facts.map(|(name, value)| server_fact(name, value)))
    }

    /// The world's folder as `server.toml` names it, and whether the server has made it yet.
    fn host_world_folder(&self, dir: &Path) -> (String, bool) {
        let mut folder = self.servers.shown("world", "name");
        if folder.trim().is_empty() {
            folder = "world".to_string();
        }
        let made = dir.join(&folder).is_dir();
        (folder, made)
    }
}
