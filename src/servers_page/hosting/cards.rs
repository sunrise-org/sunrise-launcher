//! The servers on the Hosting page: each as a card built as a saved server's and a
//! world's are (`join::cards`): a picture, its name over a status line (Survival · Stopped, or
//! Running with its address and how many play), a Start or Stop icon button and a "…" menu
//! (`menu.rs`). Pressing a card opens the server's own page.
use super::widgets::start_off_reason;
use super::*;
use crate::join::{group_digits, more_button, server_row, RowParts};
use crate::widgets::button::{icon_button, icon_only, primary, Look, Size, Style};
use crate::widgets::label::name_over;

const ICON: f32 = 40.;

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
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(tokens::HERO))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Hosting")),
            )
            .child(
                primary("hosting-create", tr("Create")).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.open_host_create(cx);
                        cx.notify();
                    },
                )),
            );
        let problem = self
            .host_problem(cx)
            .filter(|_| self.servers.create.is_none());
        let mut cards = div().flex().flex_col().gap(px(crate::tokens::LIST_GAP));
        if self.servers.list.is_empty() {
            cards = cards.child(div().text_color(rgb(p.muted)).child(tr("No server yet.")));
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
                        .gap(px(16.))
                        .max_w(px(1180.))
                        .child(header)
                        .children(problem)
                        .child(cards),
                ),
            &self.theme,
        )
    }

    /// What a server's line under its name says, and in which ink: its mode and state, and while
    /// it runs its address and how many play. The state is the job's while the list is
    /// starting or stopping it.
    fn host_status_line(&mut self, dir: &Path, status: &Status) -> (String, u32) {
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
        let state = job.unwrap_or_else(|| phase_label(status));
        if status.running() && !moving {
            let mut parts = vec![state];
            parts.extend(self.share_text(status.listener));
            parts.push(trf(
                "{online} of {max} playing",
                &[
                    ("online", &group_digits(status.players.len() as u64)),
                    ("max", &group_digits(status.max_players.unwrap_or(0))),
                ],
            ));
            return (parts.join(" · "), p.success);
        }
        let line = match self.servers.mode_label(dir) {
            Some(mode) => trf("{mode} · {state}", &[("mode", &mode), ("state", &state)]),
            None => state,
        };
        (line, if moving { p.warning } else { p.muted })
    }

    /// Start or Stop of the card at `i`, an icon button as a world's Play is. Not allowed, it is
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
        let (icon, label) = if running {
            ("stop", tr("Stop"))
        } else {
            ("play", tr("Start"))
        };
        let enabled = off.is_none();
        let id = format!("host-card-power-{i}");
        if !enabled {
            let why = off.map_or(label, |why| tr(why));
            return icon_only(id, Look::new(Style::Secondary, Size::Medium).icon(icon))
                .opacity(0.4)
                .cursor_default()
                .tab_stop(false)
                .tooltip(crate::widgets::tooltip::tip(why));
        }
        let dir = dir.to_path_buf();
        icon_button(id, icon, label, Style::Secondary).on_click(cx.listener(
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

    /// One server as a card. Start and Stop act on the server they sit beside, and its card
    /// says how it goes; pressing the card opens the server's own page.
    fn host_card(
        &mut self,
        i: usize,
        dir: PathBuf,
        name: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let status = self
            .servers
            .statuses
            .get(&dir)
            .cloned()
            .unwrap_or_else(Status::stopped);
        let (line, ink) = self.host_status_line(&dir, &status);
        let power = self.host_power_button(i, &dir, &status, cx);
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
        let picture = crate::mod_icons::tile(
            None::<std::sync::Arc<gpui::Image>>,
            &dir.to_string_lossy(),
            &name,
            ICON,
        );
        server_row(
            SharedString::from(format!("host-card-{i}")),
            RowParts {
                check: None,
                picture: picture.into_any_element(),
                name: name_over(name, tokens::LABEL, Some((line.into(), ink))),
                note: None,
                buttons: vec![power.into_any_element(), more.into_any_element()],
            },
        )
        .reach()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.show_server(dir.clone(), Tab::Overview);
            cx.notify();
        }))
    }
}
