//! The servers on the Hosting page, as tiles in a grid: a picture with the server's state on it,
//! its name over its game mode, then Start or Stop, Copy address and a "…" menu (`menu.rs`).
//! Pressing a tile opens the server's own page. A server being made has a tile of its own, with
//! the step it is on over a progress bar, until its page opens.
use super::widgets::start_off_reason;
use super::*;
use crate::join::{group_digits, more_button};
use crate::selectable::selectable;
use crate::widgets::button::{button, button_working, Look, Size, Style};
use crate::widgets::feedback::progress_bar;

/// How tall a tile's picture is.
const PICTURE_H: f32 = 120.;
/// The narrowest a tile gets: room for Start, Copy address and the "…" menu side by side.
const TILE_MIN_W: f32 = 280.;
/// The gap between tiles.
const TILE_GAP: f32 = 18.;
/// The most tiles in a row, however wide the window.
const MOST_COLUMNS: usize = 6;

/// How many tiles fit in a row `width` wide, each at least [`TILE_MIN_W`].
fn tile_columns(width: f32) -> usize {
    (((width + TILE_GAP) / (TILE_MIN_W + TILE_GAP)).floor() as usize).clamp(1, MOST_COLUMNS)
}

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

    /// Opens the Create a server dialog; while a server is being made, the list shows it
    /// instead, and the next one waits for it.
    pub(crate) fn open_host_create(&mut self, cx: &mut Context<Self>) {
        self.show_hosting_list();
        self.load_hosted();
        self.close_menus();
        if !self.servers.creating {
            self.open_create(cx);
        }
    }

    /// The Hosting page's list and Create action. The header and the tiles span the page's
    /// width, so Create a server lines up with the last column at any window size.
    pub(super) fn hosting_list(&mut self, cx: &mut Context<Self>) -> Div {
        let inset = 24.;
        let creating = self.servers.creating;
        // The same head as every page from the sidebar (Skins, Discover): the title, and Create a
        // server on its right. With no server yet, the empty state below holds the one Create button.
        let create = (!self.servers.list.is_empty() || creating)
            .then(|| create_button("hosting-create", creating, cx).into_any_element());
        let header = crate::widgets::nav::page_head(tr("Hosting"), create);
        let width = self.window_width - self.rail_width_now() - 1. - 2. * inset;
        let cols = tile_columns(width) as u16;
        let mut cards = div().grid().grid_cols(cols).gap(px(TILE_GAP));
        if self.servers.list.is_empty() && !creating {
            cards = host_empty(cx);
        }
        for (i, entry) in self.servers.list.clone().into_iter().enumerate() {
            cards = cards.child(self.host_card(i, entry.dir, entry.name, cx));
        }
        if creating {
            cards = cards.child(self.host_creating_card());
        }
        crate::scrollbar::wrap_page(
            "hosting-list",
            div()
                .id("hosting-list-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(inset))
                // Under the window's controls, which sit over the page's top right corner.
                .pt(px(44.))
                .pb(px(self.room_under(24.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(24.))
                        .child(header)
                        // A problem is the dock's (`notices.rs`): above the tiles it moved them.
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
            // As the server's own header says it.
            let online = group_digits(status.players.len() as u64);
            let online = match status.max_players {
                Some(max) => trf(
                    "{online}/{max} players online",
                    &[("online", &online), ("max", &group_digits(max))],
                ),
                None => trf("{online} players online", &[("online", &online)]),
            };
            return (online, p.success);
        }
        let state = job.unwrap_or_else(|| phase_label(status));
        (state, if moving { p.warning } else { p.muted })
    }

    /// Start or Stop of the tile at `i`, across the room its row leaves. Not allowed, it is
    /// dimmed, with the reason as its tooltip. From its press until the server shows it heard,
    /// and while the server starts or stops, it works: "Starting…" or "Stopping…", turning.
    fn host_power_button(
        &mut self,
        i: usize,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let idle = self.servers.busy.is_none();
        let running = status.running();
        let working = self.tile_working(dir, status);
        // While it works the button says what it is doing, whatever the last poll said.
        let stopping = working.unwrap_or(running);
        // Start only for a server the engine reported stopped: an unknown status may be a server
        // started elsewhere, which Start would claim as this launcher's.
        let off = if working.is_some() {
            None
        } else if running {
            (!idle).then(|| crate::i18n::tr_key("Wait for the current operation to finish."))
        } else {
            start_off_reason(status, idle)
        };
        let (icon, label, busy_label, style) = if stopping {
            ("stop", tr("Stop"), tr("Stopping…"), Style::Secondary)
        } else {
            ("play", tr("Start"), tr("Starting…"), Style::Primary)
        };
        let id = format!("host-card-power-{i}");
        let look = Look::new(style, Size::Medium)
            .icon(icon)
            .working(working.is_some());
        if let Some(why) = off {
            return button_working(id, label, busy_label, look.disabled(true))
                .flex_1()
                .tooltip(crate::widgets::tooltip::tip(tr(why)));
        }
        let button = button_working(id, label, busy_label, look).flex_1();
        if working.is_some() {
            return button;
        }
        let dir = dir.to_path_buf();
        button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            if running {
                this.stop_server_in(dir.clone());
            } else {
                this.start_server_in(dir.clone());
            }
            cx.notify();
        }))
    }

    /// Whether the tile of the server in `dir` works, and on what: Some(true) on its way down,
    /// Some(false) on its way up. A press on it the server hasn't answered, this launcher's job
    /// on it, or the server saying it is stopping.
    fn tile_working(&mut self, dir: &Path, status: &Status) -> Option<bool> {
        use crate::servers_page::state::pressed::Press;
        let stop_asked = self.stop_asked(dir);
        let job = self
            .servers
            .busy
            .clone()
            .filter(|_| self.servers.job_dir.as_deref() == Some(dir));
        match self.servers.press_on(dir) {
            Some(Press::Stop | Press::ForceStop) => return Some(true),
            Some(Press::Start) if !stop_asked => return Some(false),
            _ => {}
        }
        match job.as_deref() {
            Some("Stopping") => return Some(true),
            Some("Starting" | "Restarting") => return Some(stop_asked),
            _ => {}
        }
        // A server starting on its own keeps Stop: one that can't come up must still be ended.
        (status.phase == "stopping").then_some(true)
    }

    /// Copy address of the tile at `i`, as an icon beside Start so Start keeps its words on a
    /// narrow tile: the address friends join with, once the server runs.
    fn host_copy_button(&self, i: usize, status: &Status) -> Stateful<Div> {
        let address = status
            .running()
            .then(|| self.share_text(status.listener))
            .flatten();
        let look = Look::new(Style::Secondary, Size::Medium).icon("copy-01");
        let id = format!("host-card-copy-{i}");
        let Some(address) = address else {
            return crate::widgets::button::icon_only(id, look.disabled(true)).tooltip(
                crate::widgets::tooltip::tip(tr("Start the server to get its address.")),
            );
        };
        crate::widgets::copies::copy_made(id, None, look, move |_| address.clone())
            .tooltip(crate::widgets::tooltip::tip(tr("Copy address")))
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
        let picture = tile_picture(&dir, badge, ink);
        let about = (!mode.is_empty()).then(|| (SharedString::from(mode), p.muted));
        tile_frame(p.line)
            .id(SharedString::from(format!("host-card-{i}")))
            .reach()
            .hover(|s| s.border_color(rgb(palette().focus)))
            .cursor_pointer()
            .child(picture)
            .child(
                tile_body().child(tile_name(name, about)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(power)
                        .child(copy.flex_none())
                        .child(more.flex_none()),
                ),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.show_server(dir.clone(), Tab::Overview);
                cx.notify();
            }))
    }

    /// The tile of the server being made: its name, the step it is on and a progress bar with no
    /// known end. It gives way to the server's own page once it is made; a problem is said in
    /// the dock over the page's foot.
    fn host_creating_card(&self) -> Div {
        let p = palette();
        let typed = self.servers.value(Field::Name).trim();
        let name = if typed.is_empty() {
            tr("New server").to_string()
        } else {
            typed.to_string()
        };
        let step = self
            .servers
            .job_log
            .back()
            .cloned()
            .unwrap_or_else(|| tr("Getting ready…").to_string());
        let badge = format!("{}…", tr("Setting up the server"));
        tile_frame(p.line)
            .child(tile_picture(Path::new(&name), badge, p.warning))
            .child(
                tile_body().child(tile_name(name, None)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(tokens::SMALL))
                                .text_color(rgb(p.muted))
                                .child(selectable(step)),
                        )
                        .child(progress_bar(None)),
                ),
            )
    }
}

/// A tile's frame: a card with its picture clipped to the rounded top.
fn tile_frame(edge: u32) -> Div {
    let p = palette();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .rounded(tokens::r(tokens::R_CARD))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(edge))
        .bg(rgb(p.card_color))
}

/// The part of a tile under its picture.
fn tile_body() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .px(px(16.))
        .pt(px(14.))
        .pb(px(16.))
}

/// A tile's picture, in the stand-in colour of `dir`, with `badge` in `ink` at its top right.
fn tile_picture(dir: &Path, badge: String, ink: u32) -> Div {
    let p = palette();
    div()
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
                .child(selectable(badge)),
        )
}

/// A tile's name over its game mode, both selectable, each cut short to one line.
fn tile_name(name: String, about: Option<(SharedString, u32)>) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .truncate()
                .text_size(px(tokens::BODY))
                .line_height(px((tokens::BODY + 3.).round()))
                .font_weight(FontWeight::MEDIUM)
                .child(selectable(name)),
        )
        .children(about.map(|(text, ink)| {
            div()
                .truncate()
                .text_size(px(tokens::SMALL))
                .line_height(px(tokens::SMALL + 2.))
                .text_color(rgb(ink))
                .child(selectable(text))
        }))
}

/// The Create a server button: the header's, or the empty page's. While a server is being made
/// it is dimmed, the next one waiting for it.
fn create_button(id: &'static str, creating: bool, cx: &mut Context<Launcher>) -> Stateful<Div> {
    let look = Look::new(Style::Primary, Size::Medium).icon("plus-sign");
    if creating {
        return button(id, tr("Create a server"), look.disabled(true)).tooltip(
            crate::widgets::tooltip::tip(tr("Wait until this server is made.")),
        );
    }
    button(id, tr("Create a server"), look).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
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
        Some(create_button("hosting-create-empty", false, cx).into_any_element()),
    )
}
