//! The hosted server's header: the way back to Hosting over it, then the server's picture, its
//! name with a pill saying how it is doing, and under the name the game build it runs and who is
//! on. On the right, its power buttons, Copy address and the "⋯" menu (`menu.rs`).
use super::widgets::start_off_reason;
use super::*;
use crate::servers_page::state::pressed::Press;
use crate::widgets::button::{button, button_working, icon_button_opening, Look, Size, Style};
use crate::widgets::focus::c;
use std::cell::Cell;
use std::rc::Rc;

/// The buttons' height beside the name, and the main action's (Start) taller one.
const BUTTON_HEIGHT: f32 = tokens::ACTION;
/// The narrowest the picture and name get before the header's buttons go under them.
const IDENTITY_MIN: f32 = 260.;
const START_WIDTH: f32 = 168.;
const START_WIDTH_COMPACT: f32 = 132.;
/// The server's picture beside its name.
const PICTURE: f32 = 52.;

/// Where the server is, as the header's pill and buttons show it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Power {
    Offline,
    Starting,
    Online,
    Stopping,
    /// The engine's status couldn't be read: the server may run elsewhere.
    Unknown,
}

/// What the header shows for `status`. `busy` is this launcher's job on the server under way, if
/// any: it leads, as the engine's status only catches up with it at the next poll. A start that
/// Stop was pressed on (`stop_asked`) is on its way down.
pub(super) fn power(status: &Status, busy: Option<&str>, stop_asked: bool) -> Power {
    match busy {
        Some("Starting" | "Restarting") if stop_asked => return Power::Stopping,
        Some("Starting" | "Restarting") => return Power::Starting,
        Some("Stopping") => return Power::Stopping,
        _ => {}
    }
    match status.phase.as_str() {
        "starting" | "restarting" => Power::Starting,
        "stopping" => Power::Stopping,
        "unknown" => Power::Unknown,
        _ if status.running() => Power::Online,
        _ => Power::Offline,
    }
}

/// The header's power buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Row {
    /// Start, `working` from its press until the server is seen starting.
    Start { working: bool },
    /// "Starting…" turning, and Stop.
    Starting,
    /// Restart and Stop; the one pressed works until the server is seen to act on it.
    Running { working: Option<Press> },
    /// "Stopping…" turning, and Force stop (`forcing` once it is pressed).
    Stopping { forcing: bool },
}

/// The header's power buttons for a server at `power`, with `press` the button pressed on it
/// that the server hasn't answered yet. A press keeps its button working in its place: Restart
/// stays "Restarting…" through the restart, Stop on a running server "Stopping…".
pub(super) fn row_for(power: Power, press: Option<Press>) -> Row {
    match (power, press) {
        (_, Some(Press::Restart)) => Row::Running {
            working: Some(Press::Restart),
        },
        (Power::Online, Some(Press::Stop)) => Row::Running {
            working: Some(Press::Stop),
        },
        (Power::Starting, Some(Press::Stop | Press::ForceStop)) => Row::Stopping {
            forcing: press == Some(Press::ForceStop),
        },
        (Power::Offline | Power::Unknown, press) => Row::Start {
            working: press == Some(Press::Start),
        },
        (Power::Starting, _) => Row::Starting,
        (Power::Online, _) => Row::Running { working: None },
        (Power::Stopping, press) => Row::Stopping {
            forcing: press == Some(Press::ForceStop),
        },
    }
}

impl Launcher {
    /// The header across the top of the server's page, with a hairline under it.
    pub(super) fn host_banner(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette();
        let compact = self.host_compact();
        // A job counts here only when it is this server's.
        let busy = self
            .servers
            .busy
            .clone()
            .filter(|_| self.servers.job_dir.as_deref().is_none_or(|d| d == dir));
        let power = power(status, busy.as_deref(), self.stop_asked(dir));
        let identity = self.host_identity(dir, status, power);
        let actions = self.host_banner_actions(dir, status, power, cx);
        div()
            .debug_selector(|| "host-banner".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .px(px(if compact { 20. } else { 40. }))
            .pt(px(16.))
            .pb(px(16.))
            .border_b_1()
            .border_color(rgb(p.divider))
            .child(div().flex().child(self.host_back_link(cx)))
            .child(
                div()
                    .mt(px(10.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .child(identity)
                    .child(actions),
            )
    }

    /// The server's picture, then its name with the pill and the line under it.
    fn host_identity(&self, dir: &Path, status: &Status, power: Power) -> Div {
        let p = palette();
        let name = self.hosted_title();
        let name_line = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(tokens::TITLE))
                    .line_height(px(tokens::TITLE * 1.25))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .child(crate::selectable::selectable(name.clone())),
            )
            .child(pill(power));
        let under = div()
            .mt(px(5.))
            .min_w_0()
            .truncate()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(p.muted))
            .child(crate::selectable::selectable(host_sub_line(
                self.servers.update.as_ref(),
                status,
                power,
            )));
        // Never squeezed below a readable name: short of room, the buttons wrap under it.
        div()
            .flex_1()
            .min_w(px(IDENTITY_MIN))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(crate::mod_icons::tile(
                None::<std::sync::Arc<gpui::Image>>,
                &dir.to_string_lossy(),
                &name,
                PICTURE,
            ))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(name_line)
                    .child(under),
            )
    }

    /// "‹ Hosting": back to the Hosting list.
    fn host_back_link(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        div()
            .id("host-back-hosting")
            .reach()
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(24.))
            .text_size(px(tokens::LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(p.muted))
            .cursor_pointer()
            .hover(move |s| s.text_color(rgb(p.text)))
            .child(crate::widgets::icons::line(
                "arrow-left-01",
                14.,
                c(p.muted),
            ))
            .child(tr("Hosting"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.leave_hosted();
                cx.notify();
            }))
    }

    /// The header's buttons, by where the server is (see [`Row`]), then Copy address and "⋯",
    /// always. A button pressed works, turning, until the server shows it heard, in its place
    /// and at its width.
    fn host_banner_actions(
        &mut self,
        dir: &Path,
        status: &Status,
        power: Power,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.servers.busy.is_none();
        let press = self.servers.press_on(dir);
        let large = |style: Style| Look::new(style, Size::Large);
        let mut row = div().flex().flex_none().items_center().gap(px(12.));
        match row_for(power, press) {
            Row::Start { working } => row = row.child(self.host_start(status, idle, working, cx)),
            Row::Starting => {
                row = row.child(self.host_start(status, false, true, cx));
                // A game that can't come up (a world missing its mods) would otherwise be started
                // again and again with no way to end it.
                let stopping = dir.to_path_buf();
                row = row.child(self.host_stop(false, cx, move |this| {
                    this.stop_starting_server(stopping.clone());
                }));
            }
            Row::Running { working } => {
                let free = idle && working.is_none();
                let restarting = working == Some(Press::Restart);
                let look = large(Style::Secondary)
                    .icon("refresh")
                    .disabled(!free && !restarting)
                    .working(restarting);
                let restart =
                    button_working("host-restart", tr("Restart"), tr("Restarting…"), look)
                        .h(px(BUTTON_HEIGHT))
                        .when(free, |b| {
                            b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.restart_server();
                                cx.notify();
                            }))
                        });
                let stop = match working {
                    Some(Press::Stop) => self.host_stop(true, cx, |_| {}),
                    _ => self.host_stop_unless(!free, cx),
                };
                row = row.child(restart).child(stop);
            }
            Row::Stopping { forcing } => {
                row = row.child(self.host_stop(true, cx, |_| {}));
                // Only a server whose processes are known can be made to stop.
                if status.processes.is_some() {
                    let forced = dir.to_path_buf();
                    let look = large(Style::Danger).working(forcing);
                    let force = button("host-force-stop", tr("Force stop"), look)
                        .h(px(BUTTON_HEIGHT))
                        .when(!forcing, |b| {
                            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.servers.dialog =
                                    Some(crate::servers_page::state::HostDialog::ForceStop {
                                        dir: forced.clone(),
                                    });
                                cx.notify();
                            }))
                        });
                    row = row.child(force);
                }
            }
        }
        let (listener, _) = self.servers.share_address(status);
        let address = self.share_text(listener);
        let copy = crate::widgets::copies::copy_words(
            "host-copy-address",
            tr("Copy address").into(),
            address.clone().unwrap_or_default(),
            large(Style::Secondary).disabled(address.is_none()),
        )
        .h(px(BUTTON_HEIGHT));
        row.child(copy).child(self.host_more(dir, cx))
    }

    /// Stop, or, `working`, "Stopping…" turning in its place; a click runs `stop`.
    fn host_stop(
        &self,
        working: bool,
        cx: &mut Context<Self>,
        stop: impl Fn(&mut Self) + 'static,
    ) -> Stateful<Div> {
        let look = Look::new(Style::Secondary, Size::Large).working(working);
        button_working("host-stop", tr("Stop"), tr("Stopping…"), look)
            .h(px(BUTTON_HEIGHT))
            .when(!working, |b| {
                b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    stop(this);
                    cx.notify();
                }))
            })
    }

    /// Stop of a running server, dimmed while `off` (another job is under way).
    fn host_stop_unless(&self, off: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        if !off {
            return self.host_stop(false, cx, Self::stop_server);
        }
        let look = Look::new(Style::Secondary, Size::Large).disabled(true);
        button_working("host-stop", tr("Stop"), tr("Stopping…"), look).h(px(BUTTON_HEIGHT))
    }

    /// Start, the accent, or, `working`, "Starting…" turning in its place. Off, with the reason as
    /// its tooltip, for a server whose status isn't known (see `start_off_reason`).
    fn host_start(
        &self,
        status: &Status,
        idle: bool,
        working: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let why = (!working).then(|| start_off_reason(status, idle)).flatten();
        let look = Look::new(Style::Primary, Size::Large)
            .icon("play")
            .disabled(why.is_some())
            .working(working);
        let start = self.start_sized(button_working(
            "host-start",
            tr("Start"),
            tr("Starting…"),
            look,
        ));
        match why {
            Some(why) => start.tooltip(crate::widgets::tooltip::tip(tr(why))),
            None if working => start,
            None => start.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.start_server();
                cx.notify();
            })),
        }
    }

    /// The main action's width: wide, narrower at a small window. It is Large, as tall as Play.
    fn start_sized(&self, b: Stateful<Div>) -> Stateful<Div> {
        let width = if self.host_compact() {
            START_WIDTH_COMPACT
        } else {
            START_WIDTH
        };
        b.min_w(px(width))
    }

    /// "⋯": the server's menu (Rename…, Open folder, Web panel, Delete server…), hung from it.
    fn host_more(&self, dir: &Path, cx: &mut Context<Self>) -> Stateful<Div> {
        let open = self
            .servers
            .menu
            .as_ref()
            .is_some_and(|menu| menu.dir == dir);
        let drawn = Rc::new(Cell::new(gpui::Bounds::<gpui::Pixels>::default()));
        let (write, read) = (drawn.clone(), drawn);
        let dir = dir.to_path_buf();
        icon_button_opening(
            "host-more",
            "more-horizontal",
            tr("More actions"),
            Style::Secondary,
            open,
        )
        .size(px(BUTTON_HEIGHT))
        .child(
            gpui::canvas(move |bounds, _, _| write.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            let was_open = this.servers.menu.is_some();
            this.close_menus();
            if !was_open {
                this.servers.menu = Some(crate::servers_page::state::HostMenu {
                    dir: dir.clone(),
                    button: read.get(),
                });
            }
            cx.notify();
        }))
    }
}

/// The pill beside the name: Offline, Starting…, Online or Stopping…, with a dot in its colour.
fn pill(power: Power) -> Div {
    let p = palette();
    let (word, ink) = match power {
        Power::Offline => (tr("Offline"), p.muted),
        Power::Starting => (tr("Starting…"), p.warning),
        Power::Online => (tr("Online"), p.success),
        Power::Stopping => (tr("Stopping…"), p.warning),
        Power::Unknown => (tr("Status unknown"), p.muted),
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(10.))
        .rounded_full()
        .bg(c(ink).opacity(0.14))
        .text_size(px(tokens::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ink))
        .child(div().flex_none().size(px(7.)).rounded_full().bg(rgb(ink)))
        .child(crate::selectable::selectable(word.to_string()))
}

/// "Sunrise 26.3-0.1.0 · 2/20 players online": the game build the server runs, as the build
/// chooser names builds, and while it is online who is on. Empty while nothing is known.
fn host_sub_line(check: Option<&serde_json::Value>, status: &Status, power: Power) -> String {
    let mut parts: Vec<String> = host_build(check, status).into_iter().collect();
    if power == Power::Online {
        let online = status.players.len().to_string();
        parts.push(match status.max_players {
            Some(max) => trf(
                "{online}/{max} players online",
                &[("online", &online), ("max", &max.to_string())],
            ),
            None => trf("{online} players online", &[("online", &online)]),
        });
    }
    parts.join(" · ")
}

/// The game build the server runs ("Sunrise Nightly 26.3"), or None while nothing says which.
fn host_build(check: Option<&serde_json::Value>, status: &Status) -> Option<String> {
    let release = status
        .release
        .clone()
        .or_else(|| check.and_then(|u| u["installed"].as_str().map(str::to_string)))
        .or_else(servers::runtime_release)?;
    Some(crate::sheets::build_name(&release))
}
