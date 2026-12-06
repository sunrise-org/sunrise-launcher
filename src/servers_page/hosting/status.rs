//! The Overview's "Address to share" card: the address on this network, the one friends use over
//! Tailscale, and the public one for port forwarding once the player has looked it up, each with
//! Copy address. Under them how friends join, and what the player should know about the address.
use super::overview::{pane, text_link};
use super::*;
use crate::widgets::button::{Look, Size, Style};
use crate::widgets::feedback::{dismissible, Tone};
use std::net::{IpAddr, SocketAddr};

/// How wide an address row's name is, beside its icon.
const NAME_W: f32 = 260.;

/// The LAN IP a listener is reached at: its own, or this machine's LAN IP when it listens on
/// every interface.
fn lan_ip(listener: SocketAddr) -> Option<IpAddr> {
    if listener.ip().is_unspecified() {
        servers::lan_address().filter(|ip| ip.is_ipv4() == listener.is_ipv4())
    } else {
        Some(listener.ip())
    }
}

/// What friends on this network type: the LAN address, or localhost where none was found. None
/// for a server that listens only on this computer.
fn lan_text(listener: SocketAddr) -> Option<String> {
    if listener.ip().is_loopback() {
        return None;
    }
    Some(lan_ip(listener).map_or_else(
        || format!("localhost:{}", listener.port()),
        |ip| servers::network::address(ip, listener.port()),
    ))
}

/// The port a public IPv4 address forwards to, for a listener reachable from outside.
fn public_port(listener: Option<SocketAddr>) -> Option<u16> {
    listener
        .filter(|address| address.is_ipv4() && !address.ip().is_loopback())
        .map(|address| address.port())
}

/// One address: its icon and name, the address in monospace and Copy address; or, where there
/// is no address, why not in its place.
fn address_row(
    id: &'static str,
    icon: &'static str,
    name: SharedString,
    address: Result<String, SharedString>,
    compact: bool,
) -> Div {
    let p = palette();
    let value = match &address {
        Ok(address) => div()
            .font_family(theme::MONO)
            .text_size(px(tokens::BODY))
            .child(crate::selectable::selectable(address.clone())),
        Err(why) => div()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(p.muted))
            .child(crate::selectable::selectable(why.clone())),
    };
    let copy = address.ok().map(|address| {
        crate::widgets::copies::copy_words(
            id,
            tr("Copy address").into(),
            address,
            Look::new(Style::Secondary, Size::Small),
        )
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(4.))
        .min_h(px(52.))
        .py(px(8.))
        .border_t_1()
        .border_color(rgb(p.divider))
        .text_size(px(tokens::BODY))
        .child(crate::widgets::icons::line(
            icon,
            18.,
            rgb(p.accent_ink).into(),
        ))
        .child(
            div()
                .flex_none()
                .when(!compact, |d| d.w(px(NAME_W)))
                .child(crate::selectable::selectable(name)),
        )
        .child(value.flex_1().min_w(px(160.)))
        .children(copy)
}

/// A quiet line of the card, with a hairline over it.
fn note(text: impl Into<SharedString>) -> Div {
    div()
        .pt(px(12.))
        .border_t_1()
        .border_color(rgb(palette().divider))
        .child(hint(text))
}

/// The public IP lookup failed: say so, with a cross that puts the lookup back to idle.
fn lookup_failed(cx: &mut Context<Launcher>) -> Div {
    dismissible(
        Tone::Danger,
        tr("Could not find your public IP. Check your internet connection and try again."),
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
    )
}

impl Launcher {
    /// The public address, once the player has looked it up for port forwarding.
    fn public_text(&self, listener: Option<SocketAddr>) -> Option<String> {
        let s = &self.servers;
        s.last_public_address
            .filter(|_| s.internet_address && s.public_lookup == PublicLookup::Detected)
            .zip(public_port(listener))
            .map(|(ip, port)| servers::network::address(ip.into(), port))
    }

    /// The address this server is shared at, as Copy address in the header and on its tile copy
    /// it: the public one once the player has looked it up, else the one on this network.
    pub(super) fn share_text(&self, listener: Option<SocketAddr>) -> Option<String> {
        self.public_text(listener)
            .or_else(|| listener.and_then(lan_text))
    }

    /// "Address to share": a row for each address friends can use, how they join with it, and
    /// what the player should know about it (a port waiting for a restart, port forwarding).
    /// None while there is no address to give (its status can't be read, or its port is being
    /// saved).
    pub(super) fn host_address_card(
        &mut self,
        listener: Option<SocketAddr>,
        saved: Option<u16>,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let compact = self.host_compact();
        let mut card = pane(tr("Address to share"), None);
        let address = listener?;
        let Some(lan) = lan_text(address) else {
            return Some(card.child(note(tr("This server listens only on this computer."))));
        };
        card = card.child(address_row(
            "host-lan-copy",
            "home-01",
            tr("On this network").into(),
            Ok(lan),
            compact,
        ));
        if self.tailnet_running() == Some(true) {
            let tailnet = self.tailnet_address(address).ok_or_else(|| {
                SharedString::from(tr("No game address is available through Tailscale."))
            });
            card = card.child(address_row(
                "host-tailnet-copy",
                "globe-02",
                tr("Friends over the internet · Tailscale").into(),
                tailnet,
                compact,
            ));
        }
        if let Some(public) = self.public_text(listener) {
            card = card.child(address_row(
                "host-public-copy",
                "globe-02",
                tr("Over the internet · port forwarding").into(),
                Ok(public),
                compact,
            ));
        }
        card = card.child(note(tr(
            "Friends: Multiplayer › Add Server › paste the address",
        )));
        if lan_ip(address).is_none() {
            card = card.child(hint(tr(
                "No local network address was found. localhost works only on this computer.",
            )));
        }
        if let Some((running, saved)) = Some(address.port())
            .zip(saved)
            .filter(|(running, saved)| status.phase == "running" && running != saved)
        {
            card = card.child(hint(trf(
                "The server is running on port {running}. Restart to use saved port {saved}.",
                &[
                    ("running", &running.to_string()),
                    ("saved", &saved.to_string()),
                ],
            )));
        }
        Some(card.child(self.host_port_forwarding(listener, cx)))
    }

    /// Port forwarding, for a player without Tailscale: a link that offers to look up the
    /// public IP, then what looking it up does, Detect public IP, and which port to forward.
    fn host_port_forwarding(
        &mut self,
        listener: Option<SocketAddr>,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut panel = div().flex().flex_col().items_start().gap(px(8.)).pt(px(8.));
        let Some(port) = public_port(listener) else {
            return panel;
        };
        let s = &self.servers;
        if !s.internet_address {
            return panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(hint(tr("Forwarding a port on your router instead?")))
                    .child(text_link(
                        "host-public-address-offer",
                        tr("Find your public IP"),
                        cx,
                        |this| {
                            this.servers.internet_address = true;
                            this.servers.reset_public_lookup();
                        },
                    )),
            );
        }
        let lookup = s.public_lookup;
        if let Some(ip) = s
            .last_public_address
            .filter(|_| lookup != PublicLookup::Detected)
        {
            panel = panel.child(hint(trf(
                "Last detected public IP: {ip}.",
                &[("ip", &ip.to_string())],
            )));
        }
        if lookup != PublicLookup::Detected {
            panel = panel.child(hint(tr(
                "Detecting your public IPv4 sends a direct request to ipify outside the launcher proxy. ipify sees this connection's IP address. The request does not check whether your server is reachable.",
            )));
        }
        let detect = self.host_button(
            "host-public-address-detect",
            tr(if lookup == PublicLookup::Detected {
                "Refresh public IP"
            } else {
                "Detect public IP"
            }),
            s.public_lookup_in_flight.is_none(),
            cx,
            |this, _| this.find_server_public_address(),
        );
        let hide = self.host_button(
            "host-public-address-hide",
            tr("Hide"),
            true,
            cx,
            |this, _| {
                this.servers.internet_address = false;
                this.servers.reset_public_lookup();
            },
        );
        panel = panel.child(div().flex().gap(px(8.)).child(detect).child(hide));
        panel = panel.children((lookup == PublicLookup::Failed).then(|| lookup_failed(cx)));
        panel.child(hint(trf(
            "Forward TCP port {port} on your router to this computer and allow it through your firewall. If your provider uses CGNAT, you need a public IP or a tunnel.",
            &[("port", &port.to_string())],
        )))
    }
}
