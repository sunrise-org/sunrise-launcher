//! A server's live status: its address, console and players.
use super::widgets::*;
use super::*;
use crate::widgets::feedback::{dismissible, Tone};

/// The LAN address a listener is reached at, when the address card shows a local one: the
/// listener's own IP, or this machine's LAN IP when it listens on every interface.
fn lan_ip(
    listener: Option<std::net::SocketAddr>,
    internet: bool,
    local_only: bool,
) -> Option<std::net::IpAddr> {
    listener
        .filter(|_| !internet && !local_only)
        .and_then(|address| {
            if address.ip().is_unspecified() {
                servers::lan_address().filter(|ip| ip.is_ipv4() == address.is_ipv4())
            } else {
                Some(address.ip())
            }
        })
}

/// Local network or Internet: which address the Overview shares. Changing it starts the public
/// address lookup over.
fn network_choice(internet: bool, cx: &mut Context<Launcher>) -> Div {
    chip_group(
        "host-address-network",
        &[("lan", "Local network"), ("internet", "Internet")],
        if internet { "internet" } else { "lan" },
        cx,
        |this, value| {
            let internet = value == "internet";
            if internet != this.servers.internet_address {
                this.servers.internet_address = internet;
                this.servers.reset_public_lookup();
            }
        },
    )
}

impl Launcher {
    /// The address this server is shared at, as the address card shows it and its copy button
    /// copies it: the public one in internet mode once detected, else the local one.
    pub(super) fn share_text(&self, listener: Option<std::net::SocketAddr>) -> Option<String> {
        let s = &self.servers;
        let internet = s.internet_address;
        let local_only = listener.is_some_and(|address| address.ip().is_loopback());
        let public_port = listener
            .filter(|address| address.is_ipv4() && !address.ip().is_loopback())
            .map(|address| address.port());
        if internet {
            s.last_public_address
                .filter(|_| s.public_lookup == PublicLookup::Detected)
                .zip(public_port)
                .map(|(ip, port)| servers::network::address(ip.into(), port))
        } else {
            listener.filter(|_| !local_only).map(|listener| {
                lan_ip(Some(listener), internet, local_only).map_or_else(
                    || format!("localhost:{}", listener.port()),
                    |ip| servers::network::address(ip, listener.port()),
                )
            })
        }
    }

    /// The Overview's address facts: "Address to share" with Copy and the choice of network,
    /// and in internet mode "On this network" with the LAN address too. Then what the player
    /// should know about the address (port forwarding, the public IP lookup), as quiet lines
    /// under the facts.
    pub(super) fn host_address_rows(
        &mut self,
        listener: Option<std::net::SocketAddr>,
        saved: Option<u16>,
        status: &Status,
        name_width: f32,
        cx: &mut Context<Self>,
    ) -> (Vec<Div>, Div) {
        let s = &self.servers;
        let internet = s.internet_address;
        let lookup = s.public_lookup;
        let local_only = listener.is_some_and(|address| address.ip().is_loopback());
        let public_port = listener
            .filter(|address| address.is_ipv4() && !address.ip().is_loopback())
            .map(|address| address.port());
        let lan = lan_ip(listener, internet, local_only);
        let address = self.share_text(listener);

        let modes = network_choice(internet, cx);
        let shown = address.clone().unwrap_or_else(|| {
            tr(match (internet, lookup) {
                _ if local_only => "Local connections only",
                (true, _) if listener.is_some() && public_port.is_none() => {
                    "Public IPv4 unavailable for this listener"
                }
                (true, PublicLookup::Idle) => "Public IP not detected",
                (true, PublicLookup::Loading(_)) => "Finding public IP…",
                (true, PublicLookup::Failed) => "Public IP unavailable",
                _ => "Server port unavailable",
            })
            .to_owned()
        });
        let found = address.is_some();
        let value = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(14.))
            .gap_y(px(6.))
            .child(
                div()
                    .min_w_0()
                    .when(!found, |d| d.text_color(rgb(palette().muted)))
                    .child(crate::selectable::selectable(shown)),
            )
            .children(address.map(|address| {
                crate::widgets::motion_bits::copy_icon("host-address-copy", address)
            }))
            // The network the address is for, at the row's right.
            .child(div().ml_auto().child(modes));
        let mut facts = vec![fact(tr("Address to share"), value, name_width)];
        // In internet mode the address above is the public one; friends on the same Wi-Fi still
        // use the local one.
        let local = listener
            .filter(|_| internet && !local_only)
            .and_then(|listener| {
                lan_ip(Some(listener), false, false)
                    .map(|ip| servers::network::address(ip, listener.port()))
            });
        if let Some(local) = local {
            facts.push(fact(
                tr("On this network"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(crate::selectable::selectable(local.clone()))
                    .child(crate::widgets::motion_bits::copy_icon(
                        "host-lan-copy",
                        local,
                    )),
                name_width,
            ));
        }
        let notes = self.host_address_notes(listener, saved, status, lan, cx);
        (facts, notes)
    }

    /// What the address rows leave to say, as quiet lines: who can reach the address, the public
    /// IP lookup and port forwarding, and a port waiting for a restart.
    fn host_address_notes(
        &mut self,
        listener: Option<std::net::SocketAddr>,
        saved: Option<u16>,
        status: &Status,
        lan: Option<std::net::IpAddr>,
        cx: &mut Context<Self>,
    ) -> Div {
        let s = &self.servers;
        let internet = s.internet_address;
        let lookup = s.public_lookup;
        let last = s.last_public_address;
        let port = listener.map(|address| address.port());
        let local_only = listener.is_some_and(|address| address.ip().is_loopback());
        let public_port = listener
            .filter(|address| address.is_ipv4() && !address.ip().is_loopback())
            .map(|address| address.port());
        let mut panel = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .py(px(12.))
            .border_t_1()
            .border_color(rgb(palette().divider));
        if local_only {
            panel = panel.child(hint(tr("This server listens only on this computer.")));
        } else if internet && (listener.is_none() || public_port.is_some()) {
            if listener.is_none() {
                panel = panel.child(hint(tr("Server port unavailable")));
            }
            if let Some(ip) =
                last.filter(|_| lookup != PublicLookup::Detected || public_port.is_none())
            {
                panel = panel.child(hint(trf(
                    "Last detected public IP: {ip}.",
                    &[("ip", &ip.to_string())],
                )));
            }
            panel = panel
                .child(hint(tr(
                    "Detecting your public IPv4 sends a direct request to ipify outside the launcher proxy. ipify sees this connection's IP address. The request does not check whether your server is reachable.",
                )))
                .child(self.host_button(
                    "host-public-address-detect",
                    tr(if lookup == PublicLookup::Detected {
                        "Refresh public IP"
                    } else {
                        "Detect public IP"
                    }),
                    s.public_lookup_in_flight.is_none(),
                    cx,
                    |this, _| this.find_server_public_address(),
                ));
            if lookup == PublicLookup::Failed {
                panel = panel.child(dismissible(
                    Tone::Danger,
                    tr(
                        "Could not find your public IP. Check your internet connection and try again.",
                    ),
                    None,
                    "host-public-lookup-dismiss",
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        if this.servers.public_lookup_in_flight.is_none()
                            && this.servers.public_lookup == PublicLookup::Failed
                        {
                            this.servers.public_lookup = PublicLookup::Idle;
                        }
                        cx.notify();
                    }),
                ));
            }
            if let Some(port) = public_port {
                panel = panel.child(hint(trf(
                    "Forward TCP port {port} on your router to this computer and allow it through your firewall. If your provider uses CGNAT, you need a public IP or a tunnel.",
                    &[("port", &port.to_string())],
                )));
            }
        } else if !internet && lan.is_some() {
            panel = panel.child(hint(tr(
                "Friends on the same Wi-Fi: Multiplayer, Add Server, then paste this address.",
            )));
        } else if !internet && listener.is_some() {
            panel = panel.child(hint(tr(
                "No local network address was found. localhost works only on this computer.",
            )));
        }

        if let Some(port) = public_port.filter(|_| !internet && lan.is_some()) {
            panel = panel.child(hint(trf(
                "Friends elsewhere can't reach it as it is: use Tailscale below, or forward TCP port {port} on your router to this computer.",
                &[("port", &port.to_string())],
            )));
        }
        if let Some((running, saved)) = port
            .zip(saved)
            .filter(|(running, saved)| status.phase == "running" && running != saved)
        {
            panel = panel.child(hint(trf(
                "The server is running on port {running}. Restart to use saved port {saved}.",
                &[
                    ("running", &running.to_string()),
                    ("saved", &saved.to_string()),
                ],
            )));
        }
        panel
    }

    pub(super) fn host_console(&mut self, running: bool, cx: &mut Context<Self>) -> Div {
        let lines: Vec<Div> = self
            .servers
            .log
            .iter()
            .enumerate()
            .map(|(n, l)| {
                div()
                    .when(l.starts_with("> "), |d| {
                        d.text_color(rgb(palette().accent_ink))
                    })
                    .child(crate::selectable::Selectable::styled(
                        ("host-console-line", n),
                        gpui::StyledText::new(l.clone()),
                    ))
            })
            .collect();
        let whole = self
            .servers
            .log
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        let log = div()
            .id("host-console")
            .track_scroll(&self.servers.console_scroll.handle)
            .h(px(220.))
            .pl(px(16.))
            // Room for the copy button.
            .pr(px(44.))
            .pb(px(10.))
            .overflow_y_scroll()
            .font_family(theme::MONO)
            .text_size(px(tokens::SMALL))
            .line_height(px(18.))
            .text_color(rgb(palette().muted))
            .when(lines.is_empty(), |d| {
                d.child(crate::selectable::selectable(tr(if running {
                    "Waiting for the server's log…"
                } else {
                    "The server's log shows here while it runs."
                })))
            })
            .children(lines);
        let input = if running {
            self.field(
                Field::Command,
                crate::i18n::tr_key("Type a command: say Hello, time set day…"),
                400.,
                cx,
            )
            .flex_1()
            .h(px(tokens::FIELD))
            .px(px(0.))
            .border_0()
            .bg(rgb(palette().field))
            .font_family(theme::MONO)
            .text_size(px(tokens::SMALL))
            .text_color(rgb(palette().text))
            .into_any_element()
        } else {
            div()
                .h(px(tokens::FIELD))
                .flex()
                .items_center()
                .text_size(px(tokens::SMALL))
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(tr(
                    "Start the server to type commands",
                )))
                .into_any_element()
        };
        let well = div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .pt(px(10.))
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .border_1()
            .border_color(rgb(palette().divider))
            .bg(rgb(palette().field))
            .child(div().relative().child(log).when(!whole.is_empty(), |d| {
                d.child(crate::code_box::copy_button("host-console".into(), whole))
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(16.))
                    .border_t_1()
                    .border_color(rgb(palette().divider))
                    .child(div().text_color(rgb(palette().accent_ink)).child("›"))
                    .child(input),
            );
        div()
            .flex()
            .flex_col()
            .child(sub_head(tr("Console")))
            .child(well)
    }

    pub(super) fn host_players(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let running = status.running();
        let idle = self.servers.busy.is_none();
        let ops = servers::names(dir, "ops.json");
        let whitelist = servers::entries(dir, "whitelist.json");
        let banned = servers::names(dir, "banned-players.json");
        let is_op = |n: &str| ops.iter().any(|o| o.eq_ignore_ascii_case(n));
        let op_button =
            |this: &Self, id: ElementId, name: String, op: bool, cx: &mut Context<Self>| {
                this.host_button(
                    id,
                    tr(if op {
                        "Remove operator"
                    } else {
                        "Make operator"
                    }),
                    idle,
                    cx,
                    move |this, _| {
                        let verb = if op { "deop" } else { "op" };
                        this.server_command(
                            crate::i18n::tr_key("Changing operators"),
                            vec![verb.into(), name.clone()],
                        );
                    },
                )
            };

        let mut online = Vec::new();
        for (i, p) in status.players.clone().into_iter().enumerate() {
            let op = is_op(&p.name);
            let (kick, ban) = (p.name.clone(), p.name.clone());
            let actions = div()
                .child(op_button(
                    self,
                    ElementId::named_usize("host-online-op", i),
                    p.name.clone(),
                    op,
                    cx,
                ))
                .child(self.host_button(
                    ElementId::named_usize("host-kick", i),
                    tr("Kick"),
                    running,
                    cx,
                    move |this, _| this.api_command(format!("kick {kick}")),
                ))
                .child(self.host_action(
                    crate::widgets::button::Style::Danger,
                    ElementId::named_usize("host-ban", i),
                    tr("Ban"),
                    running,
                    cx,
                    move |this, _| this.api_command(format!("ban {ban}")),
                ));
            let ping = p
                .ping
                .map(|ms| trf("{ms} ms ping", &[("ms", &ms.to_string())]));
            let about = match (op, ping) {
                (true, Some(ping)) => Some(trf("Operator · {ping}", &[("ping", &ping)])),
                (true, None) => Some(tr("Operator").to_string()),
                (false, ping) => ping,
            };
            let face = self.head(&p.uuid, 28.);
            online.push(Self::host_person(p.name, about, face, actions));
        }
        let online = if online.is_empty() {
            flat_note(tr(if running {
                "Nobody is playing right now."
            } else {
                "The server is stopped."
            }))
        } else {
            rows(online)
        };

        let friends_only = self
            .servers
            .shown("server", "whitelist")
            .parse::<bool>()
            .unwrap_or(true);
        let mut allowed = vec![row(
            tr("Friends only"),
            tr(if friends_only {
                "On: only the players below can join."
            } else {
                "Off: anyone who has the address can join."
            }),
            div().child(
                switch("host-friends-only", friends_only).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.set_setting("server.whitelist", (!friends_only).to_string());
                        cx.notify();
                    },
                )),
            ),
        )];
        let refused = self
            .servers
            .invalid
            .and_then(|(f, e)| (f == Field::AddPlayer).then_some(e));
        let add = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.host_field(Field::AddPlayer, tr("A player's name"), 240., cx))
            .child(
                // As tall as the name field beside it.
                self.host_button("host-let-in", tr("Let in"), idle, cx, |this, _| {
                    this.add_player()
                })
                .h(px(tokens::FIELD)),
            )
            .children(refused.map(|e| {
                dismissible(
                    Tone::Danger,
                    tr(e),
                    None,
                    "host-add-player-invalid-dismiss",
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.servers.invalid = None;
                        cx.notify();
                    }),
                )
            }));
        allowed.push(add);
        let mut people: Vec<(String, String)> = whitelist.clone();
        for op in &ops {
            if !people.iter().any(|(n, _)| n.eq_ignore_ascii_case(op)) {
                people.push((op.clone(), String::new()));
            }
        }
        for (i, (name, uuid)) in people.into_iter().enumerate() {
            let op = is_op(&name);
            let listed = whitelist.iter().any(|(n, _)| n == &name);
            let mut actions = div().child(op_button(
                self,
                ElementId::named_usize("host-allowed-op", i),
                name.clone(),
                op,
                cx,
            ));
            if listed {
                let gone = name.clone();
                actions = actions.child(self.host_button(
                    ElementId::named_usize("host-allowed-remove", i),
                    tr("Remove"),
                    idle,
                    cx,
                    move |this, _| {
                        this.server_command(
                            crate::i18n::tr_key("Updating the list"),
                            vec!["whitelist".into(), "remove".into(), gone.clone()],
                        );
                    },
                ));
            }
            let face = if uuid.is_empty() {
                div().flex_none().size(px(28.))
            } else {
                self.head(&uuid, 28.)
            };
            let about = match (op, listed) {
                (true, true) => Some(tr("Operator: can run every command")),
                (true, false) => Some(tr("Operator (not on the list: can join anyway)")),
                _ => None,
            };
            allowed.push(Self::host_person(
                name,
                about.map(str::to_string),
                face,
                actions,
            ));
        }

        let mut tab = div()
            .flex()
            .flex_col()
            .child(sub_head(tr("Online now")))
            .child(online)
            .child(sub_head(tr("Who may join")))
            .child(rows(allowed));
        if !banned.is_empty() {
            let banned_rows = banned
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let pardon = name.clone();
                    let unban = self.host_button(
                        ElementId::named_usize("host-unban", i),
                        tr("Unban"),
                        running,
                        cx,
                        move |this, _| this.api_command(format!("pardon {pardon}")),
                    );
                    row(name, "", div().child(unban))
                })
                .collect();
            tab = tab
                .child(sub_head(tr("Banned")))
                .children(
                    (!running).then(|| hint(tr("Start the server to unban someone.")).pb(px(8.))),
                )
                .child(rows(banned_rows));
        }
        tab
    }
}
