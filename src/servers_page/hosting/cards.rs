//! The servers on the Hosting page, as tiles in a grid: a picture with the server's state on it,
//! its name over its game mode, then Start or Stop, Copy address and a "…" menu (`menu.rs`).
//! Pressing a tile opens the server's own page.
use super::widgets::start_off_reason;
use super::*;
use crate::join::{group_digits, more_button};
use crate::widgets::button::{button, Look, Size, Style};
use crate::widgets::label::name_over;

/// How tall a tile's picture is.
const PICTURE_H: f32 = 120.;

impl Launcher {
    /// Loads the list of hosted servers the first time it is wanted.
    pub(crate) fn load_hosted(&mut self) {
        if self.servers.loaded {
            return;
        }
        self.servers.list = servers::list();
        self.servers.modes.clear();
        self.servers.loaded = true;
    }

    /// Reads every hosted server's status again at the next tick.
    pub(crate) fn refresh_hosted(&mut self) {
        self.servers.polled = None;
    }

    /// Opens the Create a server dialog.
    pub(crate) fn open_host_create(&mut self, cx: &mut Context<Self>) {
        self.show_hosting_list();
        self.load_hosted();
        self.close_menus();
        self.open_create(cx);
    }

    /// The Hosting page's list and Create action.
    pub(super) fn hosting_list(&mut self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let inset = if self.host_compact() { 20. } else { 32. };
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(tokens::HERO))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Hosting")),
                    )
                    .child(
                        div()
                            .text_size(px(tokens::BODY))
                            .text_color(rgb(p.muted))
                            .child(crate::selectable::selectable(tr(
                                "Servers that run on this computer. Friends join with the address.",
                            ))),
                    ),
            )
            // With no server yet, the empty state below holds the one Create button.
            .when(!self.servers.list.is_empty(), |d| {
                d.child(create_button("hosting-create", cx))
            });
        let problem = self
            .host_problem(cx)
            .filter(|_| self.servers.create.is_none());
        let cols = if self.host_compact() { 2 } else { 3 };
        let mut cards = div().grid().grid_cols(cols).gap(px(18.));
        if self.servers.list.is_empty() {
            cards = host_empty(cx);
        }
        for (i, entry) in self.servers.list.clone().into_iter().enumerate() {
            cards = cards.child(self.host_card(i, entry.dir, entry.name, cx));
        }
        crate::scrollbar::wrap_page(
            "hosting-list",
            div()
                .id("hosting-list-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(inset))
                .pt(px(44.))
                .pb(px(24.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(24.))
                        .max_w(px(1180.))
                        .child(header)
                        .children(problem)
                        .child(cards),
                ),
            &self.theme,
        )
    }

    /// What the badge on a server's picture says, and in which ink: how many play while it
    /// runs, else its state (the job's while the list is starting or stopping it).
    fn host_badge(&self, dir: &Path, status: &Status) -> (String, u32) {
        let p = palette();
        let working = self.servers.job_dir.as_deref() == Some(dir);
        let job = self
            .servers
            .busy
            .clone()
            .filter(|_| working)
            .map(|doing| format!("{}…", tr(&doing)));
        let moving = job.is_some()
            || matches!(
                status.phase.as_str(),
                "starting" | "restarting" | "stopping"
            );
        if status.running() && !moving {
            let online = trf(
                "{online} of {max} playing",
                &[
                    ("online", &group_digits(status.players.len() as u64)),
                    ("max", &group_digits(status.max_players.unwrap_or(0))),
                ],
            );
            return (online, p.success);
        }
        let state = job.unwrap_or_else(|| phase_label(status));
        (state, if moving { p.warning } else { p.muted })
    }

    /// Start or Stop of the tile at `i`, across the room its row leaves. Not allowed, it is
    /// dimmed, with the reason as its tooltip.
    fn host_power_button(
        &self,
        i: usize,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let idle = self.servers.busy.is_none();
        let running = status.running();
        // Start only for a server the engine reported stopped: an unknown status may be a server
        // started elsewhere, which Start would claim as this launcher's.
        let off = if running {
            (!idle).then(|| crate::i18n::tr_key("Wait for the current operation to finish."))
        } else {
            start_off_reason(status, idle)
        };
        let (icon, label, style) = if running {
            ("stop", tr("Stop"), Style::Secondary)
        } else {
            ("play", tr("Start"), Style::Primary)
        };
        let id = format!("host-card-power-{i}");
        let look = Look::new(style, Size::Medium).icon(icon);
        if let Some(why) = off {
            return button(id, label, look.disabled(true))
                .flex_1()
                .tooltip(crate::widgets::tooltip::tip(tr(why)));
        }
        let dir = dir.to_path_buf();
        button(id, label, look).flex_1().on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if running {
                    this.stop_server_in(dir.clone());
                } else {
                    this.start_server_in(dir.clone());
                }
                cx.notify();
            },
        ))
    }

    /// Copy address of the tile at `i`: the address friends join with, once the server runs.
    fn host_copy_button(&self, i: usize, status: &Status) -> Stateful<Div> {
        let address = status
            .running()
            .then(|| self.share_text(status.listener))
            .flatten();
        let look = Look::new(Style::Secondary, Size::Medium);
        let id = format!("host-card-copy-{i}");
        let Some(address) = address else {
            return button(id, tr("Copy address"), look.icon("copy-01").disabled(true)).tooltip(
                crate::widgets::tooltip::tip(tr("Start the server to get its address.")),
            );
        };
        crate::widgets::copies::copy_words(id, tr("Copy address").into(), address, look)
    }

    /// One server as a tile. Start and Stop act on the server they sit on, and its badge says
    /// how it goes; pressing the tile opens the server's own page.
    fn host_card(
        &mut self,
        i: usize,
        dir: PathBuf,
        name: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette();
        let status = self
            .servers
            .statuses
            .get(&dir)
            .cloned()
            .unwrap_or_else(Status::stopped);
        let (badge, ink) = self.host_badge(&dir, &status);
        let mode = self.servers.mode_label(&dir).unwrap_or_default();
        let power = self.host_power_button(i, &dir, &status, cx);
        let copy = self.host_copy_button(i, &status);
        let open = self
            .servers
            .menu
            .as_ref()
            .is_some_and(|menu| menu.dir == dir);
        let menu_dir = dir.clone();
        let more = more_button(
            format!("host-card-{i}-more"),
            open,
            cx,
            move |this, button| {
                this.servers.menu = Some(crate::servers_page::state::HostMenu {
                    dir: menu_dir.clone(),
                    button,
                });
            },
        );
        let picture = div()
            .relative()
            .h(px(PICTURE_H))
            .bg(rgb(p.tile(&dir.to_string_lossy()).fill))
            .child(
                div()
                    .absolute()
                    .top(px(12.))
                    .right(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(rgb(p.card_color).opacity(0.85))
                    .text_size(px(tokens::SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ink))
                    .child(div().size(px(7.)).rounded_full().bg(rgb(ink)))
                    .child(badge),
            );
        let about = (!mode.is_empty()).then(|| (SharedString::from(mode), p.muted));
        div()
            .id(SharedString::from(format!("host-card-{i}")))
            .reach()
            .flex()
            .flex_col()
            .min_w_0()
            .rounded(tokens::r(tokens::R_CARD))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.card_color))
            .hover(|s| s.border_color(rgb(palette().focus)))
            .cursor_pointer()
            .child(picture)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(16.))
                    .child(name_over(name, tokens::BODY, about))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(power)
                            .child(copy)
                            .child(more),
                    ),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.show_server(dir.clone(), Tab::Overview);
                cx.notify();
            }))
    }
}

/// The Create a server button: the header's, or the empty page's.
fn create_button(id: &'static str, cx: &mut Context<Launcher>) -> Stateful<Div> {
    button(
        id,
        tr("Create a server"),
        Look::new(Style::Primary, Size::Medium).icon("plus-sign"),
    )
    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
        this.open_host_create(cx);
        cx.notify();
    }))
}

/// The page with no server yet: the empty state every page shares, with Create a server as the
/// one thing to do.
fn host_empty(cx: &mut Context<Launcher>) -> Div {
    crate::widgets::feedback::empty_state_icon(
        Some("server-stack"),
        tr("No servers yet"),
        tr("Host a world your friends can join."),
        Some(create_button("hosting-create-empty", cx).into_any_element()),
    )
}
